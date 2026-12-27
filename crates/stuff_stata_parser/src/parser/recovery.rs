use super::Parser;
use crate::ParseErrorType;
use ruff_text_size::Ranged;
use stuff_stata_ast::token::{Token, TokenKind as K};

impl Parser<'_> {
    /// Synchronize at the statement boundary, including in semicolon mode.
    pub(super) fn check_delimiters(&mut self, tokens: &[Token]) {
        let mut open = Vec::new();
        for &token in tokens {
            match token.kind() {
                K::Lpar | K::Lsqb => open.push(token),
                K::Rpar | K::Rsqb => {
                    let expected = if token.kind() == K::Rpar {
                        K::Lpar
                    } else {
                        K::Lsqb
                    };
                    if !open.pop().is_some_and(|opener| opener.kind() == expected) {
                        self.error(ParseErrorType::UnbalancedDelimiter, token.range());
                        return;
                    }
                }
                _ => {}
            }
        }
        if let Some(last) = open.last() {
            self.error(ParseErrorType::UnbalancedDelimiter, last.range());
        }
    }
}
