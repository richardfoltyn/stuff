use super::{Parser, command::name_end, condition_end, span};
use crate::ParseErrorType;
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::{
    BlockKind, Expr, MacroKind, Prefix, ProtectedKind, Stmt, StmtBlock, StmtDirective, StmtIf,
    StmtMacro, StmtProgram, StmtProtected,
    token::{Token, TokenKind as K},
};

pub(super) fn abbreviation(word: &str, full: &str, minimum: usize) -> bool {
    word.len() >= minimum && full.starts_with(word)
}

pub(crate) fn embedded_language(word: &str) -> Option<ProtectedKind> {
    match word {
        "m" | "mata" => Some(ProtectedKind::Mata),
        "python" => Some(ProtectedKind::Python),
        _ => None,
    }
}

pub(crate) fn simple_prefix(word: &str) -> bool {
    abbreviation(word, "capture", 3)
        || abbreviation(word, "quietly", 3)
        || abbreviation(word, "noisily", 3)
        || word == "nobreak"
}

impl Parser<'_> {
    pub(super) fn parse_statement(&mut self, depth: usize) -> Stmt {
        let tokens = std::mem::take(&mut self.statement);
        let range = span(&tokens);
        let (prefixes, rest) = self.prefixes(&tokens);
        let word = rest.first().map_or("", |token| self.text(*token));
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
            "else" if rest.get(1).is_some_and(|t| self.text(*t) == "if") => Some(BlockKind::ElseIf),
            "else" => Some(BlockKind::Else),
            "while" => Some(BlockKind::While),
            "foreach" => Some(BlockKind::Foreach),
            w if abbreviation(w, "forvalues", 4) => Some(BlockKind::Forvalues),
            "{" if !prefixes.is_empty() => Some(BlockKind::Prefix),
            _ => None,
        };
        let program = abbreviation(word, "program", 4)
            && rest
                .get(1)
                .is_none_or(|t| !matches!(self.text(*t), "drop" | "list" | "dir" | "query"));
        let protected = if abbreviation(word, "input", 3) {
            Some(ProtectedKind::Input)
        } else if rest.len() == 1 || rest.get(1).is_some_and(|t| t.kind() == K::Colon) {
            embedded_language(word)
        } else {
            None
        };
        if let Some(kind) = protected {
            return self.parse_protected(&tokens, rest, kind);
        }
        if depth >= 128 && (program || block.is_some()) {
            self.error(ParseErrorType::NestingLimit, range);
        } else if program {
            return self.parse_program(rest, range, prefixes, depth);
        } else if let Some(kind) = block {
            let condition_start = if kind == BlockKind::ElseIf { 2 } else { 1 };
            if tokens.last().is_some_and(|t| t.kind() == K::Lbrace) {
                let condition =
                    if matches!(kind, BlockKind::If | BlockKind::ElseIf | BlockKind::While) {
                        let condition = &rest[condition_start..rest.len() - 1];
                        self.check_delimiters(condition);
                        self.required_expression(condition, rest[condition_start - 1].range())
                    } else {
                        None
                    };
                self.advance();
                let (body, end) = self.parse_suite(Some(K::Rbrace), depth + 1);
                return Stmt::Block(StmtBlock {
                    range: range
                        .cover(end.unwrap_or_else(|| body.last().map_or(range, Ranged::range))),
                    prefixes,
                    kind,
                    header: range,
                    condition,
                    body,
                    end,
                });
            }
            if matches!(kind, BlockKind::If | BlockKind::ElseIf | BlockKind::Else) {
                let arguments = &rest[condition_start..];
                let split = if kind == BlockKind::Else {
                    0
                } else {
                    condition_end(self.source, arguments)
                };
                if split < arguments.len() {
                    let condition = self.parse_expression(&arguments[..split]);
                    let body = self.parse_simple(&arguments[split..]);
                    self.advance();
                    return Stmt::If(StmtIf {
                        range,
                        prefixes,
                        condition,
                        body: Box::new(body),
                    });
                }
            }
            self.error(ParseErrorType::ExpectedCommand, range);
        }
        let stmt = self.parse_simple(&tokens);
        self.advance();
        stmt
    }

    fn parse_program(
        &mut self,
        rest: &[Token],
        range: TextRange,
        prefixes: Vec<Prefix>,
        depth: usize,
    ) -> Stmt {
        let name_index = if rest
            .get(1)
            .is_some_and(|t| abbreviation(self.text(*t), "define", 3))
        {
            2
        } else {
            1
        };
        let name = rest.get(name_index).map_or_else(
            || {
                self.error(ParseErrorType::ExpectedName, range);
                TextRange::empty(range.end())
            },
            Ranged::range,
        );
        self.advance();
        let (body, end) = self.parse_suite(Some(K::Name), depth + 1);
        Stmt::Program(StmtProgram {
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

    fn parse_simple(&mut self, tokens: &[Token]) -> Stmt {
        let (prefixes, rest) = self.prefixes(tokens);
        let range = span(tokens);
        let word = rest.first().map_or("", |t| self.text(*t));
        if abbreviation(word, "local", 3) || abbreviation(word, "global", 2) {
            let kind = if word.starts_with('l') {
                MacroKind::Local
            } else {
                MacroKind::Global
            };
            if rest.len() < 2 {
                self.error(ParseErrorType::ExpectedName, range);
                return self.parse_command(range, prefixes, rest);
            }
            let mut end = 2;
            while end < rest.len()
                && rest[end - 1].end() == rest[end].start()
                && matches!(
                    rest[end].kind(),
                    K::Name | K::LocalMacro | K::GlobalMacro | K::Number
                )
            {
                end += 1;
            }
            let value = &rest[end..];
            let expression = if value.first().is_some_and(|token| token.kind() == K::Equal) {
                self.check_delimiters(&value[1..]);
                self.required_expression(&value[1..], value[0].range())
            } else {
                None
            };
            return Stmt::Macro(StmtMacro {
                range,
                prefixes,
                kind,
                name: span(&rest[1..end]),
                value: (!value.is_empty()).then(|| span(value)),
                expression,
            });
        }
        if let Some(kind) = embedded_language(word)
            && rest.get(1).is_some_and(|t| t.kind() == K::Colon)
            && rest.len() > 2
        {
            return Stmt::Protected(StmtProtected {
                range,
                kind,
                header: span(&tokens[..tokens.len() - rest.len() + 2]),
                body: span(&rest[2..]),
                end: None,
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
        let (token, found) = self.tokens.protected(kind);
        let body = token.range();
        self.advance();
        let end = if found
            && self
                .statement
                .first()
                .is_some_and(|t| self.text(*t) == "end")
        {
            let end = self.statement[0].range();
            self.advance();
            Some(end)
        } else {
            self.error(ParseErrorType::ExpectedEnd, body);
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
            let word = self.text(first);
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
                    | "bys"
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
