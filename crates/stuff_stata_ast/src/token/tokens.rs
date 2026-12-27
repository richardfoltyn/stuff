use super::Token;
use ruff_text_size::{Ranged, TextRange};
use std::ops::Deref;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tokens {
    raw: Vec<Token>,
}
impl Tokens {
    #[must_use]
    pub fn new(tokens: Vec<Token>) -> Self {
        Self { raw: tokens }
    }
    #[must_use]
    pub fn in_range(&self, range: TextRange) -> &[Token] {
        let start = self.partition_point(|token| token.start() < range.start());
        let end = self.partition_point(|token| token.end() <= range.end());
        &self[start..end.max(start)]
    }
}
impl Deref for Tokens {
    type Target = [Token];
    fn deref(&self) -> &Self::Target {
        &self.raw
    }
}
impl<'a> IntoIterator for &'a Tokens {
    type Item = &'a Token;
    type IntoIter = std::slice::Iter<'a, Token>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
