use crate::{
    Mode, ParseError,
    lexer::Lexer,
    parser::{condition_end, embedded_language, simple_prefix},
};
use ruff_text_size::{Ranged, TextRange, TextSize};
use std::borrow::Cow;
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Gettoken {
    Other,
    Arguments,
    Options,
    ParseCharacters,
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

    pub(crate) fn accept_line_literal(&mut self, token: Token) {
        self.lexer.accept_line_literal(token.range());
    }

    pub(crate) fn statement(
        &mut self,
        tokens: &mut Vec<Token>,
        percent_macros: bool,
        mata_end: bool,
    ) -> Token {
        tokens.clear();
        let mut embedded = None;
        let mut separated = true;
        let mut depth = 0usize;
        let mut gettoken = Gettoken::Other;
        loop {
            let kind = self.lexer.next_token(
                gettoken == Gettoken::ParseCharacters,
                percent_macros,
                mata_end,
            );
            let token = self.lexer.current();
            if kind != TokenKind::EndOfFile {
                self.tokens.push(token);
            }
            if kind.is_boundary() {
                return token;
            }
            // Stata removes block comments without inserting spaces. Coalesce
            // fragments only in the parser view. The complete token stream
            // above retains each original name, macro and comment for edits.
            if kind == TokenKind::BlockComment {
                continue;
            }
            if !separated
                && kind.is_name_part()
                && let Some(previous) = tokens.last_mut()
                && previous.kind().is_name_part()
                && previous.end() < token.start()
            {
                *previous = Token::new(TokenKind::Name, previous.range().cover(token.range()));
                continue;
            }
            separated = kind.is_trivia();
            if !kind.is_trivia() {
                match kind {
                    TokenKind::Name
                        if depth == 0
                            && gettoken == Gettoken::Other
                            && self.keyword(token) == "gettoken"
                            && self.command_position(tokens) =>
                    {
                        gettoken = Gettoken::Arguments;
                    }
                    TokenKind::Comma if depth == 0 && gettoken == Gettoken::Arguments => {
                        gettoken = Gettoken::Options;
                    }
                    TokenKind::Lpar | TokenKind::Lsqb => {
                        if depth == 0
                            && gettoken == Gettoken::Options
                            && kind == TokenKind::Lpar
                            && let Some(&option) = tokens.last()
                            && option.kind() == TokenKind::Name
                            && "parse".starts_with(self.keyword(option).as_ref())
                        {
                            gettoken = Gettoken::ParseCharacters;
                        }
                        depth += 1;
                    }
                    TokenKind::Rpar | TokenKind::Rsqb => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 && gettoken == Gettoken::ParseCharacters {
                            gettoken = Gettoken::Options;
                        }
                    }
                    _ => {}
                }
                tokens.push(token);
                if kind == TokenKind::Colon {
                    // A leading /// can defer the first inline code until
                    // the next physical line.
                    embedded = self.embedded_language(tokens);
                } else if kind == TokenKind::Lbrace
                    && self.delimiter() == Delimiter::Semicolon
                    && self.embedded_language(tokens) == Some(ProtectedKind::Mata)
                {
                    // The first semicolon belongs to Mata. Hand off the body
                    // immediately, before lexing any of it as Stata.
                    return token;
                }
            }
            if matches!(kind, TokenKind::Colon | TokenKind::NonLogicalNewline)
                && let Some(language) = embedded
                && let Some(body) = self.lexer.inline_protected(language)
            {
                self.tokens.push(body);
                tokens.push(body);
            }
        }
    }

    /// Recover structural keywords such as `forv/*...*/alues` from the
    /// existing tokens. A keyword's source range still includes the comment.
    pub(crate) fn keyword(&self, token: Token) -> Cow<'src, str> {
        let raw = &self.source[token.range()];
        if token.kind() != TokenKind::Name || !raw.contains("/*") {
            return Cow::Borrowed(raw);
        }
        let start = self
            .tokens
            .partition_point(|part| part.start() < token.start());
        Cow::Owned(
            self.tokens[start..]
                .iter()
                .take_while(|part| part.end() <= token.end())
                .filter(|part| part.kind() != TokenKind::BlockComment)
                .map(|part| &self.source[part.range()])
                .collect(),
        )
    }

    fn embedded_language(&self, tokens: &[Token]) -> Option<ProtectedKind> {
        let [before @ .., name, _marker] = tokens else {
            return None;
        };
        let language = embedded_language(&self.keyword(*name))?;
        self.command_position(before).then_some(language)
    }

    fn command_position(&self, before: &[Token]) -> bool {
        // The name in `by m:`, `frame m:` or `local m:` is not a command.
        let mut prior = before
            .rsplit(|t| t.kind() == TokenKind::Colon)
            .next()
            .unwrap();
        while let Some((first, rest)) = prior.split_first() {
            match self.keyword(*first).as_ref() {
                "if" => prior = &rest[condition_end(self.source, rest)..],
                "else" | "{" => prior = rest,
                word if simple_prefix(word) => prior = rest,
                _ => return false,
            }
        }
        true
    }

    pub(crate) fn protected(&mut self, kind: ProtectedKind, braced: bool) -> (Token, bool) {
        let (token, found) = self.lexer.protected(kind, braced);
        if !token.range().is_empty() {
            self.tokens.push(token);
        }
        (token, found)
    }

    /// Keep a validated _byobs body opaque to token-based edits too.
    pub(crate) fn protect_body(&mut self, range: TextRange) {
        if !range.is_empty() {
            let start = self.tokens.partition_point(|t| t.end() <= range.start());
            let end = self.tokens.partition_point(|t| t.start() < range.end());
            self.tokens
                .splice(start..end, [Token::new(TokenKind::Protected, range)]);
        }
    }

    pub(crate) fn finish(self) -> (Tokens, Vec<ParseError>) {
        (Tokens::new(self.tokens), self.lexer.finish())
    }
}
