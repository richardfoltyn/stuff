use crate::{
    Mode, ParseError,
    lexer::Lexer,
    parser::{condition_end, embedded_language, simple_prefix},
};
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
                if kind == TokenKind::Colon
                    && let Some(language) = self.inline_language(tokens)
                    && let Some(body) = self.lexer.inline_protected(language)
                {
                    embedded = Some(language);
                    self.tokens.push(body);
                    tokens.push(body);
                }
            }
        }
    }

    fn inline_language(&self, tokens: &[Token]) -> Option<ProtectedKind> {
        let [before @ .., name, _colon] = tokens else {
            return None;
        };
        let language = embedded_language(&self.source[name.range()])?;
        // The name in `by m:`, `frame m:` or `local m:` is not a command.
        let mut prior = before.rsplit(|t| t.kind() == TokenKind::Colon).next()?;
        let text = |t: &Token| &self.source[t.range()];
        while let Some((first, rest)) = prior.split_first() {
            match text(first) {
                "if" => prior = &rest[condition_end(self.source, rest)..],
                "else" => prior = rest,
                word if simple_prefix(word) => prior = rest,
                _ => return None,
            }
        }
        Some(language)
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
