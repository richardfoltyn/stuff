use crate::{ParseError, ParseErrorType, Parsed, token_source::TokenSource};
pub(crate) use expression::condition_end;
pub use options::ParseOptions;
use ruff_text_size::{Ranged, TextLen, TextRange, TextSize};
pub(crate) use statement::{embedded_language, simple_prefix};
use stuff_stata_ast::{
    Delimiter, Mod, ModModule, ProtectedKind, Stmt, StmtProtected, Suite,
    token::{Token, TokenKind},
};

mod command;
mod expression;
mod options;
mod recovery;
mod statement;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Braces {
    Modern,
    Legacy,
    Inherited,
}

pub(crate) struct Parser<'src> {
    source: &'src str,
    tokens: TokenSource<'src>,
    errors: Vec<ParseError>,
    statement: Vec<Token>,
    boundary: Token,
    // Before version 8 a closing brace could follow code on the same line.
    braces: Braces,
    // Explicit pre-3.2 version declarations use percent macro references.
    percent_macros: bool,
    // This is only a parsing hint. The semantic model decides whether a
    // declaration is live and a particular call can use its option names.
    option_syntax: std::collections::HashSet<&'src str>,
}

fn span(tokens: &[Token]) -> TextRange {
    tokens[0].range().cover(tokens[tokens.len() - 1].range())
}

impl<'src> Parser<'src> {
    pub(crate) fn new(source: &'src str, options: ParseOptions) -> Self {
        Self {
            source,
            tokens: TokenSource::from_source(source, options.mode, TextSize::default()),
            errors: Vec::new(),
            statement: Vec::new(),
            braces: Braces::Modern,
            percent_macros: false,
            option_syntax: std::collections::HashSet::new(),
            boundary: Token::new(TokenKind::EndOfFile, TextRange::default()),
        }
    }

    pub(crate) fn parse(mut self) -> Parsed<Mod> {
        self.advance();
        let body = self.parse_suite(None, 0).0;
        let syntax = Mod::Module(ModModule {
            range: TextRange::up_to(self.source.text_len()),
            body,
        });
        let (tokens, lex_errors) = self.tokens.finish();
        self.errors.extend(lex_errors);
        self.errors.sort_by_key(Ranged::start);
        Parsed {
            syntax,
            tokens,
            errors: self.errors,
        }
    }

    fn advance(&mut self) {
        loop {
            self.boundary = self
                .tokens
                .statement(&mut self.statement, self.percent_macros);
            if !self.statement.is_empty() || self.boundary.kind() == TokenKind::EndOfFile {
                break;
            }
        }
        if !self.statement.is_empty()
            && self.boundary.kind() == TokenKind::EndOfFile
            && self.tokens.delimiter() == Delimiter::Semicolon
            && self.statement[0].kind() != TokenKind::Directive
        {
            self.error(ParseErrorType::MissingSemicolon, self.boundary.range());
        }
    }

    fn text(&self, token: Token) -> &'src str {
        &self.source[token.range()]
    }
    fn error(&mut self, error: ParseErrorType, location: TextRange) {
        self.errors.push(ParseError { error, location });
    }

    fn parse_suite(
        &mut self,
        closing: Option<TokenKind>,
        depth: usize,
    ) -> (Suite, Option<TextRange>) {
        let mut body = Vec::new();
        let mut defined_program = false;
        while let Some(&first) = self.statement.first() {
            // Ado files can end their definitions with a bare exit followed
            // by arbitrary documentation. The last definition may be in Mata.
            if closing.is_none()
                && defined_program
                && self.statement.len() == 1
                && self.text(first) == "exit"
                && self.boundary.kind() == TokenKind::Newline
                && match body.last() {
                    Some(Stmt::Program(p)) => p.end.is_some(),
                    Some(Stmt::Protected(p)) => p.kind == ProtectedKind::Mata && p.end.is_some(),
                    _ => false,
                }
                && !self.source[self.boundary.end().to_usize()..]
                    .trim()
                    .is_empty()
            {
                let (tail, _) = self.tokens.protected(ProtectedKind::Exit, false);
                body.push(Stmt::Protected(StmtProtected {
                    range: first.range().cover(tail.range()),
                    kind: ProtectedKind::Exit,
                    header: first.range(),
                    body: tail.range(),
                    end: None,
                }));
                break;
            }
            let marker = if first.kind() == TokenKind::Rbrace {
                Some(TokenKind::Rbrace)
            } else if self.statement.len() == 1 && self.tokens.keyword(first) == "end" {
                Some(TokenKind::Name)
            } else {
                None
            };
            if let Some(marker) = marker {
                if closing == Some(marker) {
                    if marker == TokenKind::Name {
                        // The caller must restore its syntax before reading
                        // the first command following a program's end.
                        return (body, Some(first.range()));
                    }
                    // Pre-8 Stata ignores text following a closing brace.
                    // Retain the entire line in place, including annotations.
                    if self.statement.len() > 1
                        && (self.braces != Braces::Legacy
                            || self.statement[1..]
                                .iter()
                                .any(|t| matches!(t.kind(), TokenKind::Lbrace | TokenKind::Rbrace)))
                    {
                        self.error(ParseErrorType::ExpectedCommand, self.statement[1].range());
                    }
                    let end = span(&self.statement);
                    self.advance();
                    return (body, Some(end));
                }
                if closing == Some(TokenKind::Rbrace) && marker == TokenKind::Name {
                    break;
                }
                self.error(
                    if marker == TokenKind::Rbrace {
                        ParseErrorType::UnexpectedClosingBrace
                    } else {
                        ParseErrorType::UnexpectedEnd
                    },
                    first.range(),
                );
                self.advance();
            } else {
                // Braces inside raw arguments can be literal pairs, e.g.
                // local tag {cmd:sum}. Only split an unmatched final brace.
                if closing == Some(TokenKind::Rbrace)
                    && self
                        .statement
                        .last()
                        .is_some_and(|t| t.kind() == TokenKind::Rbrace)
                    && !self.statement.iter().any(|t| t.kind() == TokenKind::Lbrace)
                    && (self.braces == Braces::Legacy || !self.raw_macro())
                {
                    let end = self.statement.pop().unwrap().range();
                    if self.braces == Braces::Modern {
                        self.error(ParseErrorType::InlineClosingBrace, end);
                    }
                    body.push(self.parse_statement(depth));
                    return (body, Some(end));
                }
                let stmt = self.parse_statement(depth);
                defined_program |= matches!(&stmt, Stmt::Program(p) if p.end.is_some());
                body.push(stmt);
            }
        }
        if let Some(closing) = closing {
            let location = self
                .statement
                .first()
                .map_or(self.boundary.range(), Ranged::range);
            self.error(
                if closing == TokenKind::Rbrace {
                    ParseErrorType::ExpectedClosingBrace
                } else {
                    ParseErrorType::ExpectedEnd
                },
                location,
            );
        }
        (body, None)
    }
}
