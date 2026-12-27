use super::{Parser, span};
use crate::ParseErrorType;
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::{
    Expr, ExprOpaque, InRange, OptionArgument, Plot, Prefix, Stmt, StmtCommand, Weight,
    token::{Token, TokenKind as K},
};
use stuff_stata_stdlib::builtins;

fn weight_name(name: &str) -> bool {
    name == "weight" || Weight::canonical_name(name).is_some()
}

pub(super) fn group_end(tokens: &[Token], start: usize) -> usize {
    let mut depth = 0;
    for (i, token) in tokens.iter().enumerate().skip(start) {
        match token.kind() {
            K::Lpar | K::Lsqb => depth += 1,
            K::Rpar | K::Rsqb => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
    }
    tokens.len()
}

pub(super) fn name_end(tokens: &[Token]) -> usize {
    let mut end = 1;
    while end < tokens.len()
        && tokens[end - 1].end() == tokens[end].start()
        && tokens[end].kind().is_name_part()
    {
        end += 1;
    }
    end
}

/// Syntax determines which positions can be parsed. The semantic model
/// separately decides whether a particular name is eligible for expansion.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Arguments {
    Raw,
    Options,
    Using,
    Varlist,
    Assignment,
    Egen,
    Assert,
    Syntax,
}

impl Arguments {
    fn assignment(self) -> bool {
        matches!(self, Self::Assignment | Self::Egen)
    }

    fn varlist(self) -> bool {
        self == Self::Varlist || self.assignment()
    }
}

struct Grammar {
    subcommand: bool,
    arguments: Arguments,
}

impl Grammar {
    fn for_command(name: &str) -> Option<Self> {
        use Arguments::{Assert, Assignment, Egen, Options, Raw, Syntax, Using, Varlist};
        let (subcommand, arguments) = match name {
            "generate" | "replace" | "scalar" => (false, Assignment),
            "egen" => (false, Egen),
            "syntax" => (false, Syntax),
            "assert" => (false, Assert),
            "regress" | "summarize" | "describe" | "list" | "count" | "tabulate" | "tabstat"
            | "mean" | "total" | "logit" | "probit" | "correlate" | "collapse" | "keep"
            | "drop" | "sort" | "order" | "rename" | "browse" | "edit" | "inspect" | "predict"
            | "xtreg"
            // Community commands with reviewed varlist forms.
            | "reghdfe" | "apc_ie" | "apc_cglim" | "wgtcollapse" | "ipfraking" => (false, Varlist),
            "use" | "save" | "append" => (false, Using),
            "merge" | "import" | "export" => (true, Using),
            "program" | "set" | "log" | "graph" | "estimates" | "frame" | "tsset" | "sysuse" => {
                (true, Options)
            }
            "matrix" | "file" | "return" | "ereturn" | "char" | "label" | "notes" => (true, Raw),
            "display" | "gettoken" | "tokenize" | "args" | "confirm" | "unab" => (false, Raw),
            "do" | "run" | "version" | "clear" | "exit" | "error" | "break" | "continue"
            | "tempvar" | "tempfile" | "tempname" | "marksample" | "markout" | "mark" | "which"
            | "preserve" | "restore" | "expand" | "duplicates" | "levelsof" | "tab1" | "tab2"
            | "esttab" | "estout" | "oaxaca" | "byperron" => (false, Options),
            _ => return None,
        };
        Some(Self {
            subcommand,
            arguments,
        })
    }
}

impl Parser<'_> {
    pub(super) fn parse_command(
        &mut self,
        range: TextRange,
        prefixes: Vec<Prefix>,
        tokens: &[Token],
    ) -> Stmt {
        let mut command = StmtCommand {
            range,
            prefixes,
            name: range,
            subcommand: None,
            arguments: None,
            varlist: None,
            weights: Vec::new(),
            expression: None,
            assignment: None,
            qualifier: None,
            in_range: None,
            using: None,
            plots: Vec::new(),
            options: Vec::new(),
            opaque: Vec::new(),
        };
        if tokens.is_empty() {
            self.error(ParseErrorType::ExpectedCommand, range);
            return Stmt::Command(Box::new(command));
        }
        let end = name_end(tokens);
        command.name = span(&tokens[..end]);
        let spelling = &self.source[command.name];
        let name = builtins::command(spelling).unwrap_or(spelling);
        let mut args = &tokens[end..];
        command.arguments = (!args.is_empty()).then(|| span(args));
        if matches!(name, "twoway" | "tw") {
            if self.parse_plots(&mut command, args).is_none() {
                command.plots.clear();
                command.options.clear();
                command.opaque = vec![span(tokens)];
            }
            return Stmt::Command(Box::new(command));
        }
        if name == "scalar"
            && let Some(first) = args.first()
            && matches!(self.text(*first), "drop" | "list" | "dir")
        {
            command.subcommand = Some(first.range());
            return Stmt::Command(Box::new(command));
        }
        let grammar = if let Some(grammar) = Grammar::for_command(name) {
            grammar
        } else if self.option_syntax.contains(spelling) && args.iter().any(|t| t.kind() == K::Comma)
        {
            Grammar {
                subcommand: false,
                arguments: Arguments::Options,
            }
        } else {
            command.opaque.push(span(tokens));
            return Stmt::Command(Box::new(command));
        };
        if grammar.subcommand
            && args.first().is_some_and(|token| token.kind() == K::Name)
            && name_end(args) == 1
        {
            command.subcommand = Some(args[0].range());
            args = &args[1..];
        }
        if name == "matrix"
            && command.subcommand.is_some()
            && let [equal, rhs @ ..] = args
            && equal.kind() == K::Equal
        {
            command.assignment = self.try_parse_expression(rhs);
        } else if name == "label"
            && command.subcommand.is_some_and(|range| {
                builtins::subcommand(name, &self.source[range]) == Some("define")
            })
        {
            self.parse_arguments(&mut command, Arguments::Options, args);
        } else if grammar.arguments != Arguments::Raw {
            self.parse_arguments(&mut command, grammar.arguments, args);
        }
        if grammar.arguments.assignment()
            && command.assignment.is_none()
            && !args
                .iter()
                .any(|token| token.kind().is_macro() || token.kind() == K::Equal)
        {
            self.error(ParseErrorType::ExpectedAssignment, command.name);
        }
        Stmt::Command(Box::new(command))
    }

    /// Keep dynamic layers, || notation and unrecognized plot grammars opaque.
    fn parse_plots(&self, command: &mut StmtCommand, mut args: &[Token]) -> Option<()> {
        if args.iter().any(|token| token.kind().is_macro()) {
            return None;
        }
        while args.first()?.kind() == K::Lpar {
            let (layer, rest) = args.split_at(group_end(args, 0));
            let [_, name, inner @ .., close] = layer else {
                return None;
            };
            if close.kind() != K::Rpar {
                return None;
            }
            let mut end = 0;
            while end < inner.len() && inner[end].kind() != K::Comma {
                end = if inner[end].kind() == K::Lpar {
                    group_end(inner, end)
                } else {
                    end + 1
                };
            }
            let data = &inner[..end];
            let expression = match self.text(*name) {
                "scatter" | "line" | "connected"
                    if data.len() >= 2 && data.iter().all(|t| t.kind() == K::Name) =>
                {
                    None
                }
                "function"
                    if data.len() >= 3
                        && self.text(data[0]) == "y"
                        && data[1].kind() == K::Equal =>
                {
                    Some(self.try_parse_expression(&data[2..])?)
                }
                _ => return None,
            };
            if let Some(options) = inner.get(end + 1..) {
                self.parse_options(command, options, false);
            }
            command.plots.push(Plot {
                range: span(layer),
                name: name.range(),
                expression,
                options: std::mem::take(&mut command.options),
            });
            args = rest;
            if args.is_empty() {
                break;
            }
        }
        if command.plots.is_empty() {
            return None;
        }
        if let Some((comma, options)) = args.split_first() {
            if comma.kind() != K::Comma {
                return None;
            }
            self.parse_options(command, options, false);
        }
        command.opaque.is_empty().then_some(())
    }

    fn parse_arguments(&mut self, command: &mut StmtCommand, kind: Arguments, args: &[Token]) {
        let syntax = kind == Arguments::Syntax;
        let varlist = kind.varlist();
        let qualified = varlist || kind == Arguments::Assert;
        if syntax || qualified {
            self.check_delimiters(args);
        }
        let mut pos = 0;
        let mut start = 0;
        let mut clause = None;
        while pos < args.len() {
            let token = args[pos];
            let text = self.text(token);
            let mut next = pos + 1;
            if matches!(token.kind(), K::Lpar | K::Lsqb) {
                next = group_end(args, pos);
                // A variable named pw can also occur in an observation subscript, x[pw].
                // Only a weight declaration can omit the equals sign.
                if token.kind() == K::Lsqb
                    && args
                        .get(pos + 1)
                        .is_some_and(|t| weight_name(self.text(*t)))
                    && (syntax
                        || varlist && args.get(pos + 2).is_some_and(|t| t.kind() == K::Equal))
                {
                    self.parse_clause(command, clause, &args[start..pos], kind);
                    self.parse_weight(command, &args[pos..next], syntax);
                    start = next;
                    clause = None;
                } else if syntax
                    && token.kind() == K::Lsqb
                    && args.get(pos + 1).is_some_and(|t| t.kind() == K::Comma)
                {
                    let end = next - usize::from(args[next - 1].kind() == K::Rsqb);
                    let options = &args[pos + 2..end];
                    self.parse_options(command, options, true);
                    start = next;
                }
            } else if token.kind() == K::Comma {
                self.parse_clause(command, clause, &args[start..pos], kind);
                self.parse_options(command, &args[pos + 1..], syntax);
                return;
            } else if !syntax
                && (qualified && matches!(text, "if" | "in")
                    || text == "using" && (varlist || kind == Arguments::Using)
                    || kind.assignment() && token.kind() == K::Equal && clause.is_none())
            {
                if token.kind() == K::Equal && start == pos {
                    self.error(ParseErrorType::ExpectedName, token.range());
                }
                self.parse_clause(command, clause, &args[start..pos], kind);
                clause = Some(token);
                start = next;
            }
            pos = next;
        }
        self.parse_clause(command, clause, &args[start..], kind);
    }

    fn parse_clause(
        &mut self,
        command: &mut StmtCommand,
        clause: Option<Token>,
        tokens: &[Token],
        kind: Arguments,
    ) {
        let Some(marker) = clause else {
            if kind == Arguments::Assert {
                if tokens.is_empty() {
                    self.error(ParseErrorType::ExpectedExpression, command.name);
                }
                command.expression = self.parse_expression(tokens);
            } else if kind.varlist() && !tokens.is_empty() && command.varlist.is_none() {
                command.varlist = Some(span(tokens));
            }
            return;
        };
        if tokens.is_empty() {
            self.error(ParseErrorType::ExpectedExpression, marker.range());
            return;
        }
        match self.text(marker) {
            "if" => command.qualifier = self.parse_expression(tokens),
            // egen functions can take varlists (x* is a wildcard), and
            // others derive permanent variable labels from the literal RHS.
            "=" if kind == Arguments::Egen => {
                command.assignment = Some(Expr::Opaque(ExprOpaque {
                    range: span(tokens),
                }));
            }
            "=" => command.assignment = self.parse_expression(tokens),
            "using" => command.using = Some(span(tokens)),
            "in" => {
                let split = tokens
                    .iter()
                    .position(|t| self.text(*t) == "/")
                    .unwrap_or(tokens.len());
                if let Some(first) = self.parse_expression(&tokens[..split]) {
                    let last = if split < tokens.len() {
                        self.parse_expression(&tokens[split + 1..])
                    } else {
                        None
                    };
                    command.in_range = Some(InRange {
                        range: marker.range().cover(span(tokens)),
                        first,
                        last,
                    });
                } else {
                    command.opaque.push(span(tokens));
                }
            }
            _ => {}
        }
    }

    fn parse_weight(&mut self, command: &mut StmtCommand, tokens: &[Token], syntax: bool) {
        let Some((last, inner)) = tokens[1..].split_last() else {
            return;
        };
        if last.kind() != K::Rsqb {
            command.opaque.push(span(tokens));
            return;
        }
        let mut names = Vec::new();
        let mut expression = None;
        if syntax {
            // A macro can complete a name or generate another clause. Only expose
            // name spans for an entirely static list with an optional final slash.
            let name_tokens = if inner.last().is_some_and(|t| self.text(*t) == "/") {
                &inner[..inner.len() - 1]
            } else {
                inner
            };
            if !name_tokens.iter().all(|t| weight_name(self.text(*t))) {
                command.opaque.push(span(tokens));
                return;
            }
            names.extend(name_tokens.iter().map(Ranged::range));
        } else {
            names.push(inner[0].range());
            expression = self.parse_expression(&inner[2..]);
            if expression.is_none() {
                self.error(ParseErrorType::ExpectedExpression, inner[1].range());
            }
        }
        command.weights.push(Weight {
            range: span(tokens),
            names,
            expression,
            declaration: syntax,
        });
    }

    fn parse_options(&self, command: &mut StmtCommand, tokens: &[Token], syntax: bool) {
        let mut pos = 0;
        while pos < tokens.len() {
            let token = tokens[pos];
            if syntax && matches!(token.kind(), K::Lsqb | K::Rsqb | K::Comma) {
                pos += 1;
                continue;
            }
            if token.kind() != K::Name {
                command.opaque.push(token.range());
                pos += 1;
                continue;
            }
            let start = pos;
            pos += name_end(&tokens[pos..]);
            let name = span(&tokens[start..pos]);
            let argument = if tokens.get(pos).is_some_and(|t| t.kind() == K::Lpar) {
                let end = group_end(tokens, pos);
                let argument = span(&tokens[pos..end]);
                pos = end;
                Some(argument)
            } else {
                None
            };
            // Neither a dynamic name nor one split by comments is a single
            // editable spelling or a reliable local option declaration.
            if name != token.range() || self.text(token).contains("/*") {
                command.opaque.push(name);
            }
            command.options.push(OptionArgument {
                range: span(&tokens[start..pos]),
                name,
                argument,
            });
        }
    }
}
