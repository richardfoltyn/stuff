use crate::{Mode, ParseError, lexer::Lexer};
use ruff_text_size::{Ranged, TextSize};
use stuff_stata_ast::{
    Delimiter, ProtectedKind,
    token::{Token, TokenKind, Tokens},
};

/// Retain the complete stream, including trivia skipped when reading a logical statement.
#[derive(Debug)]
pub(crate) struct TokenSource<'src> {
    source: &'src str,
    lexer: Lexer<'src>,
    tokens: Vec<Token>,
}

impl<'src> TokenSource<'src> {
    pub(crate) fn from_source(source: &'src str, mode: Mode, start_offset: TextSize) -> Self {
        Self {
            source,
            lexer: Lexer::new(source, mode, start_offset),
            tokens: Vec::new(),
        }
    }

    pub(crate) fn delimiter(&self) -> Delimiter {
        self.lexer.delimiter()
    }

    pub(crate) fn statement(&mut self, tokens: &mut Vec<Token>) -> Token {
        tokens.clear();
        let mut embedded = None;
        loop {
            let kind = self.lexer.next_token();
            let token = self.lexer.current();
            if kind != TokenKind::EndOfFile {
                self.tokens.push(token);
            }
            if kind.is_boundary() {
                return token;
            }
            if kind == TokenKind::NonLogicalNewline
                && let Some(language) = embedded
                && let Some(body) = self.lexer.inline_protected(language)
            {
                self.tokens.push(body);
                tokens.push(body);
            }
            if !kind.is_trivia() {
                tokens.push(token);
                if kind == TokenKind::Colon && tokens.len() >= 2 {
                    let name = tokens[tokens.len() - 2];
                    let language = match &self.source[name.range()] {
                        "mata" => ProtectedKind::Mata,
                        "python" => ProtectedKind::Python,
                        _ => continue,
                    };
                    if let Some(body) = self.lexer.inline_protected(language) {
                        embedded = Some(language);
                        self.tokens.push(body);
                        tokens.push(body);
                    }
                }
            }
        }
    }

    pub(crate) fn protected(&mut self, kind: ProtectedKind) -> (Token, bool) {
        let (token, found) = self.lexer.protected(kind);
        if !token.range().is_empty() {
            self.tokens.push(token);
        }
        (token, found)
    }

    pub(crate) fn finish(self) -> (Tokens, Vec<ParseError>) {
        (Tokens::new(self.tokens), self.lexer.finish())
    }
}
