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
        let block = match word {
            "if" => Some(BlockKind::If),
            "else" if rest.get(1).is_some_and(|t| self.tokens.keyword(*t) == "if") => {
                Some(BlockKind::ElseIf)
            }
            "else" => Some(BlockKind::Else),
            "while" => Some(BlockKind::While),
            "foreach" => Some(BlockKind::Foreach),
            "forvalues" => Some(BlockKind::Forvalues),
            "{" if !prefixes.is_empty() => Some(BlockKind::Prefix),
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
            return self.parse_protected(tokens, rest, kind);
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
        if matches!(kind, BlockKind::If | BlockKind::ElseIf | BlockKind::Else) {
            let arguments = &rest[condition_start..];
            let split = if kind == BlockKind::Else {
                0
            } else {
                condition_end(self.source, arguments)
            };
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
                brace = Some(condition_start + split);
            } else if !body.is_empty() && (brace.is_none() || self.is_mata_block(body)) {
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
                return self.parse_protected(tokens, rest, kind);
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
        let Some((comma, mut options)) = attributes.split_first() else {
            return false;
        };
        if comma.kind() != K::Comma {
            return false;
        }
        while let [name, rest @ ..] = options {
            if name.kind() != K::Name || name_end(options) != 1 {
                return false;
            }
            if rest.first().is_some_and(|t| t.kind() == K::Lpar) {
                options = &rest[group_end(rest, 0)..];
            } else if matches!(
                self.tokens.keyword(*name).as_ref(),
                "plug" | "plugi" | "plugin"
            ) {
                return true;
            } else {
                options = rest;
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
        self.advance();
        let (body, end) = if plugin {
            self.check_delimiters(attributes);
            (Vec::new(), None)
        } else {
            // Without an explicit version a program runs in its caller's mode.
            let outer = std::mem::replace(&mut self.braces, Braces::Inherited);
            let suite = self.parse_suite(Some(K::Name), depth + 1);
            self.braces = outer;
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

    // A standalone display string may end at the newline. Expressions such
    // as display = "text still require the closing quote. Leave compound
    // quotes and unbalanced macro references to the lexer.
    fn line_literal(&self, word: &str, args: &[Token], string: Token) -> bool {
        let Some(text) = self.text(string).strip_prefix('"') else {
            return false;
        };
        if text.contains('"')
            || text.contains("${")
            || text.split('`').skip(1).any(|part| !part.contains('\''))
        {
            return false;
        }
        let raw = match (word, args) {
            ("display", []) => return true,
            ("display", [style, color]) => {
                let color = self.text(*color);
                return match self.text(*style) {
                    "in" => matches!(
                        color,
                        "smcl" | "red" | "blue" | "green" | "yellow" | "white"
                    ),
                    "as" => {
                        matches!(color, "text" | "txt")
                            || color.len() >= 3
                                && ["error", "result", "input"]
                                    .iter()
                                    .any(|s| s.starts_with(color))
                    }
                    _ => false,
                };
            }
            ("local" | "global", [name, tail @ ..]) if name.kind() == K::Name => {
                if let [colon, display] = tail
                    && colon.kind() == K::Colon
                    && builtins::command(self.text(*display)) == Some("display")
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

    fn parse_protected(&mut self, tokens: &[Token], rest: &[Token], kind: ProtectedKind) -> Stmt {
        let header = span(tokens);
        if kind != ProtectedKind::Input && rest.len() > 2 {
            let header = span(&tokens[..tokens.len() - rest.len() + 2]);
            let body = span(&rest[2..]);
            self.advance();
            return Stmt::Protected(StmtProtected {
                range: header.cover(body),
                kind,
                header,
                body,
                end: None,
            });
        }
        let braced =
            kind == ProtectedKind::Mata && rest.last().is_some_and(|t| t.kind() == K::Lbrace);
        let (token, found) = self.tokens.protected(kind, braced);
        let body = token.range();
        self.advance();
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
        Stmt::Protected(StmtProtected {
            range: header.cover(end.unwrap_or(body)),
            kind,
            header,
            body,
            end,
        })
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
                || word == "break" && tokens.get(1).is_some_and(|t| t.kind() == K::Lbrace);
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
