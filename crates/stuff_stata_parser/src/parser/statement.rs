use super::{
    Braces, Parser,
    command::{group_end, name_end},
    condition_end, span,
};
use crate::ParseErrorType;
use ruff_text_size::{Ranged, TextRange};
use std::borrow::Cow;
use stuff_stata_ast::{
    BlockKind, Expr, MacroKind, Prefix, ProtectedKind, Stmt, StmtBlock, StmtDirective, StmtIf,
    StmtMacro, StmtProgram, StmtProtected,
    token::{Token, TokenKind as K},
};
use stuff_stata_stdlib::builtins;

impl Braces {
    fn for_version(version: &str) -> Self {
        match version
            .split([',', ' ', '\t'])
            .next()
            .and_then(|v| v.parse::<f64>().ok())
        {
            Some(v) if v < 8.0 => Self::Legacy,
            Some(_) => Self::Modern,
            None => Self::Inherited,
        }
    }
}

pub(crate) fn embedded_language(word: &str) -> Option<ProtectedKind> {
    match word {
        "m" | "mata" => Some(ProtectedKind::Mata),
        "python" => Some(ProtectedKind::Python),
        _ => None,
    }
}

pub(crate) fn simple_prefix(word: &str) -> bool {
    matches!(
        builtins::prefix(word),
        Some("capture" | "quietly" | "noisily")
    ) || word == "nobreak"
}

fn protected_command(word: &str, rest: &[Token]) -> Option<ProtectedKind> {
    if matches!(word, "inp" | "inpu" | "input") {
        return Some(ProtectedKind::Input);
    }
    let language = embedded_language(word)?;
    (rest.len() == 1
        || rest.get(1).is_some_and(|t| t.kind() == K::Colon)
        || language == ProtectedKind::Mata && rest.len() == 2 && rest[1].kind() == K::Lbrace)
        .then_some(language)
}

// A literal at the end of the line must not hide an unfinished reference.
// In particular, a nested reference can close before the surrounding one.
fn complete_references(text: &str) -> bool {
    let mut depth = 0usize;
    for byte in text.bytes() {
        match byte {
            b'`' => depth += 1,
            b'\'' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    depth == 0 && !text.contains("${")
}

fn display_style(style: &str, value: &str) -> bool {
    match style {
        "in" => {
            value.len() >= 2
                && ["smcl", "red", "blue", "green", "yellow", "white"]
                    .iter()
                    .any(|s| s.starts_with(value))
        }
        "as" => {
            matches!(value, "text" | "txt" | "smcl")
                || value.len() >= 3
                    && ["error", "result", "input"]
                        .iter()
                        .any(|s| s.starts_with(value))
        }
        _ => false,
    }
}

impl<'src> Parser<'src> {
    fn head(&self, tokens: &[Token]) -> Cow<'src, str> {
        if tokens.is_empty() || name_end(tokens) != 1 {
            return Cow::Borrowed("");
        }
        let name = self.tokens.keyword(tokens[0]);
        builtins::command(&name).map_or(name, Cow::Borrowed)
    }

    pub(super) fn parse_statement(&mut self, depth: usize) -> Stmt {
        let tokens = std::mem::take(&mut self.statement);
        if let [version, number, ..] = tokens.as_slice()
            && self.text(*version) == "version"
            && !tokens.iter().any(|t| t.kind() == K::Colon)
        {
            self.braces = Braces::for_version(self.text(*number));
            self.percent_macros = self
                .text(*number)
                .parse::<f64>()
                .is_ok_and(|v| (1.0..3.2).contains(&v));
        }
        self.parse_statement_tokens(&tokens, depth)
    }

    // A one-line conditional can start the same multi-line protected region
    // as a top-level command. Only the innermost statement advances the lexer.
    fn parse_statement_tokens(&mut self, tokens: &[Token], depth: usize) -> Stmt {
        let range = span(tokens);
        let (prefixes, rest) = self.prefixes(tokens);
        let word = self.head(rest);
        let word = word.as_ref();
        if tokens[0].kind() == K::Directive {
            let delimiter = self.tokens.delimiter();
            if tokens.len() > 1 {
                self.error(ParseErrorType::InvalidDelimiter, tokens[1].range());
            }
            self.advance();
            return Stmt::Directive(StmtDirective { range, delimiter });
        }
        if word == "_byobs" && rest.len() == 2 && rest[1].kind() == K::Lbrace {
            return self.parse_byobs(range, prefixes);
        }
        let block = match word {
            "if" => Some(BlockKind::If),
            "else" if rest.get(1).is_some_and(|t| self.tokens.keyword(*t) == "if") => {
                Some(BlockKind::ElseIf)
            }
            // A standalone else does nothing. A separate brace line
            // starts an unconditional block even immediately after it.
            "else" if rest.len() > 1 => Some(BlockKind::Else),
            "while" => Some(BlockKind::While),
            "foreach" => Some(BlockKind::Foreach),
            "forvalues" => Some(BlockKind::Forvalues),
            "{" if !prefixes.is_empty() || rest.len() == 1 => Some(BlockKind::Prefix),
            _ => None,
        };
        let program = word == "program"
            && rest.get(1).is_none_or(|t| {
                let subcommand = self.tokens.keyword(*t);
                !matches!(subcommand.as_ref(), "drop" | "query")
                    && !matches!(
                        builtins::subcommand("program", &subcommand),
                        Some("dir" | "list")
                    )
            });
        if let Some(kind) = protected_command(word, rest) {
            return Stmt::Protected(self.parse_protected(tokens, rest, prefixes, kind));
        }
        if depth >= 128 && (program || block.is_some()) {
            self.error(ParseErrorType::NestingLimit, range);
        } else if program {
            return self.parse_program(rest, range, prefixes, depth);
        } else if let Some(kind) = block {
            let outer = self.braces;
            for prefix in &prefixes {
                if &self.source[prefix.name] == "version"
                    && let Some(args) = prefix.arguments
                {
                    self.braces = Braces::for_version(&self.source[args]);
                }
            }
            let stmt = self.parse_block(tokens, rest, prefixes, kind, depth);
            self.braces = outer;
            return stmt;
        }
        let stmt = self.parse_simple(tokens);
        self.advance();
        stmt
    }

    pub(super) fn raw_macro(&self) -> bool {
        let (_, rest) = self.prefixes(&self.statement);
        matches!(self.head(rest).as_ref(), "local" | "global")
            && !rest.iter().any(|t| t.kind() == K::Equal)
    }

    // Validate a compact condition containing a computed name such as
    // e(stat_`i'). Merge only in this temporary view of the condition.
    fn computed_condition(&self, condition: &[Token]) -> bool {
        let mut joined: Vec<Token> = Vec::new();
        for &token in condition {
            if token.kind().is_macro()
                && let Some(previous) = joined.last_mut()
                && previous.kind() == K::Name
                && previous.end() == token.start()
            {
                *previous = Token::new(K::Name, previous.range().cover(token.range()));
            } else {
                joined.push(token);
            }
        }
        joined.len() < condition.len() && self.try_parse_expression(&joined).is_some()
    }

    fn parse_block(
        &mut self,
        tokens: &[Token],
        rest: &[Token],
        prefixes: Vec<Prefix>,
        kind: BlockKind,
        depth: usize,
    ) -> Stmt {
        let range = span(tokens);
        let condition_start = if kind == BlockKind::ElseIf { 2 } else { 1 };
        let mut brace =
            (rest.last().is_some_and(|t| t.kind() == K::Lbrace)).then_some(rest.len() - 1);
        if matches!(kind, BlockKind::If | BlockKind::ElseIf | BlockKind::Else)
            || kind == BlockKind::While && rest.last().is_some_and(|t| t.kind() == K::Rbrace)
        {
            let arguments = &rest[condition_start..];
            let mut split = if kind == BlockKind::Else {
                0
            } else {
                condition_end(self.source, arguments)
            };
            if split == arguments.len()
                && arguments.last().is_some_and(|t| t.kind() == K::Rbrace)
                && let Some(open) = arguments.iter().position(|t| t.kind() == K::Lbrace)
                && self.computed_condition(&arguments[..open])
            {
                split = open;
            }
            let (condition, body) = arguments.split_at(split);
            if body.first().is_some_and(|t| t.kind() == K::Lbrace) {
                if let Some(last) = body.last().filter(|t| t.kind() == K::Rbrace) {
                    if self.braces == Braces::Modern {
                        self.error(ParseErrorType::InlineClosingBrace, last.range());
                    }
                    // A helper program may inherit a pre-8 caller's syntax.
                    // Leave the entire compact form opaque in that case.
                    self.advance();
                    return self.parse_command(range, Vec::new(), rest);
                }
                // In modern syntax the opening line's suffix is ignored.
                // A lone ordinary quote there cannot consume the next line.
                if self.braces == Braces::Modern
                    && let [open, quote] = body
                    && open.end() == quote.start()
                    && self.text(*quote) == "\""
                {
                    self.tokens.accept_line_literal(*quote);
                }
                brace = Some(condition_start + split);
            } else if kind != BlockKind::While
                && !body.is_empty()
                && (brace.is_none() || self.is_mata_block(body))
            {
                return self.parse_if(tokens, prefixes, condition, body, depth);
            }
        }
        if let Some(brace) = brace {
            let condition = if matches!(kind, BlockKind::If | BlockKind::ElseIf | BlockKind::While)
            {
                let condition = &rest[condition_start..brace];
                self.check_delimiters(condition);
                self.required_expression(condition, rest[condition_start - 1].range())
            } else {
                None
            };
            // Text following the opener executes only in older versions.
            // Keep it in the header, never as an independently editable body.
            self.advance();
            let (body, end) = self.parse_suite(Some(K::Rbrace), depth + 1);
            return Stmt::Block(StmtBlock {
                keyword: rest[0].range(),
                range: range.cover(end.unwrap_or_else(|| body.last().map_or(range, Ranged::range))),
                prefixes,
                kind,
                header: range,
                condition,
                body,
                end,
            });
        }
        self.error(ParseErrorType::ExpectedCommand, range);
        let stmt = self.parse_simple(tokens);
        self.advance();
        stmt
    }

    fn is_mata_block(&self, tokens: &[Token]) -> bool {
        let (_, rest) = self.prefixes(tokens);
        protected_command(&self.head(rest), rest) == Some(ProtectedKind::Mata)
    }

    fn parse_if(
        &mut self,
        tokens: &[Token],
        prefixes: Vec<Prefix>,
        condition: &[Token],
        body: &[Token],
        depth: usize,
    ) -> Stmt {
        if condition.last().is_some_and(|last| {
            last.end() == body[0].start()
                && last.kind().is_name_part()
                && body[0].kind().is_name_part()
        }) {
            // A suffix joined to a macro can be part of the condition's
            // name. Don't expose this ambiguous boundary to any edit.
            let (_, rest) = self.prefixes(&body[name_end(body)..]);
            if let Some(kind) = protected_command(&self.head(rest), rest) {
                // Only prefixes before the condition are unambiguous.
                let mut node = self.parse_protected(tokens, rest, prefixes, kind);
                node.ambiguous = true;
                return Stmt::Protected(node);
            }
            self.advance();
            return self.parse_command(span(tokens), Vec::new(), tokens);
        }
        let condition = self.parse_expression(condition);
        let body = self.parse_statement_tokens(body, depth + 1);
        Stmt::If(StmtIf {
            range: span(tokens).cover(body.range()),
            prefixes,
            condition,
            body: Box::new(body),
        })
    }

    // Only a bare, top-level plug[in] option supplies the program's body.
    // A name like plugin or an argument like properties(plugin) does not.
    fn plugin_declaration(&self, attributes: &[Token]) -> bool {
        let mut in_options = false;
        let mut pos = 0;
        while let Some(&token) = attributes.get(pos) {
            match token.kind() {
                K::Lpar | K::Lsqb => pos = group_end(attributes, pos),
                K::Comma => {
                    in_options = true;
                    pos += 1;
                }
                kind if in_options && kind.is_name_part() => {
                    let len = name_end(&attributes[pos..]);
                    pos += len;
                    if kind == K::Name
                        && len == 1
                        && attributes.get(pos).is_none_or(|t| t.kind() != K::Lpar)
                        && matches!(
                            self.tokens.keyword(token).as_ref(),
                            "plug" | "plugi" | "plugin"
                        )
                    {
                        return true;
                    }
                }
                _ => pos += 1,
            }
        }
        false
    }

    fn parse_program(
        &mut self,
        rest: &[Token],
        range: TextRange,
        prefixes: Vec<Prefix>,
        depth: usize,
    ) -> Stmt {
        let name_index = if rest.get(1).is_some_and(|t| {
            builtins::subcommand("program", &self.tokens.keyword(*t)) == Some("define")
        }) && name_end(&rest[1..]) == 1
        {
            2
        } else {
            1
        };
        let arguments = &rest[name_index..];
        let (name, attributes) = arguments.split_at(name_end(arguments).min(arguments.len()));
        let name = if name.is_empty() {
            self.error(ParseErrorType::ExpectedName, range);
            TextRange::empty(range.end())
        } else {
            span(name)
        };
        let plugin = self.plugin_declaration(attributes);
        let (body, end) = if plugin {
            self.check_delimiters(attributes);
            self.advance();
            (Vec::new(), None)
        } else {
            // Without an explicit version a program runs in its caller's mode.
            let outer = std::mem::replace(&mut self.braces, Braces::Inherited);
            let percent_macros = std::mem::take(&mut self.percent_macros);
            self.advance();
            let suite = self.parse_suite(Some(K::Name), depth + 1);
            self.braces = outer;
            self.percent_macros = percent_macros;
            if suite.1.is_some() {
                self.advance();
            }
            suite
        };
        if body.iter().any(|stmt| {
            matches!(stmt, Stmt::Command(cmd) if &self.source[cmd.name] == "syntax"
                && cmd.prefixes.is_empty() && cmd.opaque.is_empty() && !cmd.options.is_empty())
        }) && rest.get(name_index).is_some_and(|t| t.kind() == K::Name)
            && name_end(&rest[name_index..]) == 1
        {
            self.option_syntax.insert(&self.source[name]);
        }
        Stmt::Program(StmtProgram {
            keyword: rest[0].range(),
            define: (name_index == 2).then(|| rest[1].range()),
            range: range.cover(end.unwrap_or_else(|| body.last().map_or(range, Ranged::range))),
            prefixes,
            name,
            header: range,
            body,
            end,
        })
    }
    fn required_expression(&mut self, tokens: &[Token], location: TextRange) -> Option<Expr> {
        if tokens.is_empty() {
            self.error(ParseErrorType::ExpectedExpression, location);
        }
        self.parse_expression(tokens)
    }

    // Standalone capture resets _rc. A version prefix can check the
    // requested version on its own or with a modifier such as quietly.
    fn standalone_prefix(&self, tokens: &[Token], prefix: &Prefix) -> bool {
        let start = tokens.partition_point(|t| t.start() < prefix.range.start());
        let name = self.tokens.keyword(tokens[start]);
        if name != "version" {
            return simple_prefix(&name);
        }
        let Some(args) = prefix.arguments else {
            return false;
        };
        let end = tokens.partition_point(|t| t.end() <= args.end());
        let version = match &tokens[start + 1..end] {
            [v] => v,
            [v, comma, user]
                if comma.kind() == K::Comma && self.tokens.keyword(*user) == "user" =>
            {
                v
            }
            _ => return false,
        };
        version.kind() == K::Number || version.kind().is_macro()
    }

    // Recognize only complete display items before a final text literal.
    // An operator or a free macro could put the quote inside an expression.
    fn display_items(&self, mut args: &[Token]) -> bool {
        while let [first, rest @ ..] = args {
            let word = self.text(*first);
            args = match rest {
                _ if first.kind() == K::String
                    && (word.ends_with('"')
                        || word.starts_with("`\"") && word.ends_with("\"'")) =>
                {
                    rest
                }
                _ if matches!(word, "_n" | "_newline") => rest,
                [value, tail @ ..] if display_style(word, self.text(*value)) => tail,
                [open, pos, close, tail @ ..]
                    if matches!(word, "_col" | "_column")
                        && open.kind() == K::Lpar
                        && (pos.kind() == K::Number || pos.kind().is_macro())
                        && close.kind() == K::Rpar =>
                {
                    tail
                }
                [open, pos, close, tail @ ..]
                    if (first.kind() == K::Name || first.kind().is_macro())
                        && open.kind() == K::Lsqb
                        && (pos.kind() == K::Number || pos.kind().is_macro())
                        && close.kind() == K::Rsqb =>
                {
                    tail
                }
                [width, format, value, tail @ ..]
                    if word == "%"
                        && width.kind() == K::Number
                        && first.end() == width.start()
                        && width.end() == format.start()
                        && matches!(self.text(*format), "g" | "f" | "e")
                        && (value.kind() == K::Number || value.kind().is_macro()) =>
                {
                    tail
                }
                _ => return false,
            };
        }
        true
    }

    fn compound_line_literal(&self, word: &str, args: &[Token], text: &str) -> bool {
        // A raw local strips its outer quotes. An inner compound opener
        // may be intentional data, e.g. part of a command being built.
        if word == "local"
            && args.first().is_some_and(|t| t.kind() == K::Name)
            && name_end(args) == args.len()
            && let Some(body) = text.strip_suffix("\"'")
            && let Some((before, after)) = body.split_once("`\"")
        {
            return !body.contains("\"'")
                && complete_references(before)
                && complete_references(after);
        }
        // A plain final quote is printed as data by display.
        word == "display"
            && text.ends_with('"')
            && !text.contains("`\"")
            && complete_references(text)
            && self.display_items(args)
    }

    // Word extraction tokenizes the supplied list as data. A quote
    // appended to the list can be part of the last word.
    fn word_list_quote(&self, args: &[Token], string: Token) -> bool {
        let list = match args {
            [count, list] if self.text(*count) == "count" => list,
            [index, of, list]
                if self.text(*of) == "of"
                    && (index.kind().is_macro() || index.kind() == K::Number) =>
            {
                list
            }
            _ => return false,
        };
        list.kind().is_macro() && list.end() == string.start()
    }

    // In newline mode display and label variable read literal text through
    // the end of the line. An expression such as display = "text cannot.
    fn line_literal(&self, word: &str, args: &[Token], string: Token) -> bool {
        let literal = self.text(string);
        if let Some(text) = literal.strip_prefix("`\"") {
            return self.compound_line_literal(word, args, text);
        }
        let Some(text) = literal.strip_prefix('"') else {
            return false;
        };
        if text.contains('"') || !complete_references(text) {
            return false;
        }
        let raw = match (word, args) {
            ("display", _) => return self.display_items(args),
            ("label", [sub, name @ ..]) => {
                return builtins::subcommand(word, self.text(*sub)) == Some("variable")
                    && name
                        .first()
                        .is_some_and(|t| t.kind() == K::Name || t.kind().is_macro())
                    && name_end(name) == name.len();
            }
            ("matrix", [sub, matrix, equal, list]) => {
                // A trailing quote belongs to the final name in the list.
                return self.text(*sub) == "rownames"
                    && (matrix.kind() == K::Name || matrix.kind().is_macro())
                    && equal.kind() == K::Equal
                    && list.kind().is_macro()
                    && list.end() == string.start()
                    && text.is_empty();
            }
            ("local" | "global", [name, tail @ ..]) if name.kind() == K::Name => {
                if let [colon, function, args @ ..] = tail
                    && colon.kind() == K::Colon
                {
                    let name = self.text(*function);
                    return args.is_empty() && builtins::command(name) == Some("display")
                        || name == "word" && text.is_empty() && self.word_list_quote(args, string);
                }
                // A raw local can append a compound closing delimiter to
                // the value being assembled, just as it can store an opener.
                if word == "local"
                    && text == "'"
                    && let [value] = tail
                    && value.kind() == K::String
                    && self.text(*value).starts_with("`\"")
                    && value.end() == string.start()
                {
                    return true;
                }
                tail
            }
            ("return", [sub, name, tail @ ..])
                if builtins::subcommand(word, self.text(*sub)) == Some("local")
                    && name.kind() == K::Name =>
            {
                tail
            }
            _ => return false,
        };
        // A trailing quote can itself be part of a raw macro value. Require
        // a literal first token: an initial macro could expand to nothing.
        text.is_empty()
            && raw
                .first()
                .is_some_and(|t| matches!(t.kind(), K::Name | K::Number | K::String))
            && raw.last().is_some_and(|t| t.end() == string.start())
    }

    fn parse_simple(&mut self, tokens: &[Token]) -> Stmt {
        let (prefixes, rest) = self.prefixes(tokens);
        let range = span(tokens);
        // Keep the entire chain literal, including any macro argument.
        if rest.is_empty() && prefixes.iter().all(|p| self.standalone_prefix(tokens, p)) {
            return self.parse_command(range, Vec::new(), tokens);
        }
        let word = self.head(rest);
        let word = word.as_ref();
        if let [_, args @ .., string] = rest
            && string.kind() == K::String
            && self.line_literal(word, args, *string)
        {
            self.tokens.accept_line_literal(*string);
        }
        if matches!(word, "local" | "global") {
            let kind = if word.starts_with('l') {
                MacroKind::Local
            } else {
                MacroKind::Global
            };
            if rest.len() < 2 {
                self.error(ParseErrorType::ExpectedName, range);
                return self.parse_command(range, prefixes, rest);
            }
            let end = 1 + name_end(&rest[1..]);
            let value = &rest[end..];
            let expression = if value.first().is_some_and(|token| token.kind() == K::Equal) {
                self.check_delimiters(&value[1..]);
                self.required_expression(&value[1..], value[0].range())
            } else {
                None
            };
            return Stmt::Macro(StmtMacro {
                keyword: rest[0].range(),
                range,
                prefixes,
                kind,
                name: span(&rest[1..end]),
                value: (!value.is_empty()).then(|| span(value)),
                expression,
            });
        }
        self.parse_command(range, prefixes, rest)
    }

    // _byobs has its own update language. The closing line can select
    // observations for the entire body. Neither part is a Stata command
    // that the ordinary command grammar can safely rewrite.
    fn parse_byobs(&mut self, header: TextRange, prefixes: Vec<Prefix>) -> Stmt {
        let start = self.boundary.end();
        self.advance();
        while let Some(&first) = self.statement.first() {
            if first.kind() == K::Rbrace || self.tokens.keyword(first) == "end" {
                break;
            }
            let line = std::mem::take(&mut self.statement);
            self.check_byobs_line(&line);
            self.advance();
        }
        let boundary = self.statement.first().copied().unwrap_or(self.boundary);
        let body = TextRange::new(start, boundary.start());
        self.tokens.protect_body(body);
        let end = if boundary.kind() == K::Rbrace {
            let line = std::mem::take(&mut self.statement);
            self.check_byobs_line(&line);
            self.advance();
            Some(span(&line))
        } else {
            self.error(ParseErrorType::ExpectedClosingBrace, boundary.range());
            None
        };
        Stmt::Protected(StmtProtected::new(
            ProtectedKind::Byobs,
            prefixes,
            header,
            body,
            end,
        ))
    }

    fn check_byobs_line(&mut self, line: &[Token]) {
        let (first, args) = line.split_first().unwrap();
        self.check_delimiters(args);
        if let Some(brace) = args
            .iter()
            .find(|t| matches!(t.kind(), K::Lbrace | K::Rbrace))
        {
            self.error(ParseErrorType::ExpectedCommand, brace.range());
            return;
        }
        let score = self.tokens.keyword(*first) == "score";
        let mut tail = args;
        if first.kind() != K::Rbrace {
            if first.kind().is_macro() {
                // Expansion can supply a whole command or comment it out.
                return;
            }
            if !score && self.tokens.keyword(*first) != "update" {
                self.error(ParseErrorType::ExpectedCommand, first.range());
                return;
            }
            if !args
                .first()
                .is_some_and(|t| t.kind() == K::Name || t.kind().is_macro())
            {
                self.error(ParseErrorType::ExpectedName, first.range());
                return;
            }
            let Some((equal, rhs)) = args[name_end(args)..]
                .split_first()
                .filter(|(equal, _)| equal.kind() == K::Equal)
            else {
                self.error(ParseErrorType::ExpectedAssignment, first.range());
                return;
            };
            tail = self.byobs_expression(*equal, rhs);
        }
        let (mut condition, mut range) = (false, false);
        while let [marker, rest @ ..] = tail {
            match self.text(*marker) {
                "if" if !condition => condition = true,
                "in" if !range => range = true,
                // Equation and missing-value options belong to score.
                "," if score => return,
                _ => {
                    self.error(ParseErrorType::ExpectedCommand, marker.range());
                    return;
                }
            }
            tail = self.byobs_expression(*marker, rest);
        }
    }

    fn byobs_expression<'a>(&mut self, marker: Token, tokens: &'a [Token]) -> &'a [Token] {
        let mut pos = 0;
        while pos < tokens.len() {
            match tokens[pos].kind() {
                K::Lpar | K::Lsqb => pos = group_end(tokens, pos),
                K::Comma => break,
                _ if matches!(self.text(tokens[pos]), "if" | "in") => break,
                _ => pos += 1,
            }
        }
        let (expr, tail) = tokens.split_at(pos);
        if !expr.iter().any(|t| t.kind().is_macro()) {
            // A separate word after a complete expression is invalid.
            // Joined terms such as L.x may be time-series operators.
            let (head, rest) = expr.split_at(condition_end(self.source, expr));
            if let (Some(last), Some(extra)) = (head.last(), rest.first())
                && last.end() < extra.start()
            {
                self.error(ParseErrorType::ExpectedCommand, extra.range());
                return tail;
            }
        }
        self.required_expression(expr, marker.range());
        tail
    }

    fn parse_protected(
        &mut self,
        tokens: &[Token],
        rest: &[Token],
        prefixes: Vec<Prefix>,
        kind: ProtectedKind,
    ) -> StmtProtected {
        let header = span(tokens);
        if kind != ProtectedKind::Input && rest.len() > 2 {
            let header = span(&tokens[..tokens.len() - rest.len() + 2]);
            let body = span(&rest[2..]);
            self.advance();
            return StmtProtected::new(kind, prefixes, header, body, None);
        }
        let braced =
            kind == ProtectedKind::Mata && rest.last().is_some_and(|t| t.kind() == K::Lbrace);
        let (token, found) = self.tokens.protected(kind, braced);
        let body = token.range();
        if found && kind == ProtectedKind::Mata {
            // Mata's `}`, `end` and `end mata` can terminate at a physical
            // newline or EOF even under #delimit ;.
            self.boundary = self
                .tokens
                .statement(&mut self.statement, self.percent_macros, true);
        } else {
            self.advance();
        }
        let end = if found
            && self
                .statement
                .first()
                .is_some_and(|t| self.text(*t) == if braced { "}" } else { "end" })
        {
            let end = span(&self.statement);
            self.advance();
            Some(end)
        } else if kind == ProtectedKind::Input && !self.source[body].trim().is_empty() {
            // Stata can stop reading rows when it fills an existing dataset.
            // Without a marker the count is runtime-dependent. Keep the
            // remainder verbatim rather than treating possible data as code.
            None
        } else {
            self.error(
                if braced {
                    ParseErrorType::ExpectedClosingBrace
                } else {
                    ParseErrorType::ExpectedEnd
                },
                body,
            );
            None
        };
        StmtProtected::new(kind, prefixes, header, body, end)
    }

    fn prefixes<'a>(&self, mut tokens: &'a [Token]) -> (Vec<Prefix>, &'a [Token]) {
        let mut prefixes = Vec::new();
        while let Some(&first) = tokens.first() {
            if name_end(tokens) != 1 {
                break;
            }
            let spelling = self.tokens.keyword(first);
            let word = builtins::prefix(&spelling).unwrap_or(&spelling);
            let simple = simple_prefix(word)
                || matches!(word, "break" | "novarabbrev")
                    && tokens.last().is_some_and(|t| t.kind() == K::Lbrace);
            let mut end = if simple {
                1
            } else if word == "frame"
                && tokens.len() >= 3
                && tokens.last().is_some_and(|t| t.kind() == K::Lbrace)
                && name_end(&tokens[1..]) == tokens.len() - 2
            {
                // Leave the opening brace for the prefix block parser.
                tokens.len() - 1
            } else if matches!(
                word,
                "by" | "bysort"
                    | "svy"
                    | "bootstrap"
                    | "statsby"
                    | "simulate"
                    | "xi"
                    | "rolling"
                    | "version"
                    | "frame"
                    | "collect"
                    | "mi"
                    | "nestreg"
                    | "stepwise"
                    | "permute"
                    | "jackknife"
            ) {
                let Some(colon) = tokens.iter().position(|t| t.kind() == K::Colon) else {
                    break;
                };
                colon
            } else {
                break;
            };
            let arguments = (end > 1).then(|| span(&tokens[1..end]));
            if tokens.get(end).is_some_and(|t| t.kind() == K::Colon) {
                end += 1;
            }
            prefixes.push(Prefix {
                range: span(&tokens[..end]),
                name: first.range(),
                arguments,
            });
            tokens = &tokens[end..];
        }
        (prefixes, tokens)
    }
}
