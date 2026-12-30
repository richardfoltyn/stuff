use ruff_text_size::{TextLen, TextRange, TextSize};

#[derive(Debug, Clone)]
pub(super) struct Cursor<'src> {
    source: &'src str,
    rest: &'src str,
}
impl<'src> Cursor<'src> {
    pub(super) fn new(source: &'src str) -> Self {
        Self {
            source,
            rest: source,
        }
    }
    pub(super) fn offset(&self) -> TextSize {
        self.source.text_len() - self.rest.text_len()
    }
    pub(super) fn text(&self, range: TextRange) -> &'src str {
        &self.source[range]
    }
    pub(super) fn rest(&self) -> &'src str {
        self.rest
    }
    pub(super) fn first(&self) -> Option<char> {
        self.rest.chars().next()
    }
    pub(super) fn bump(&mut self) -> Option<char> {
        let ch = self.first()?;
        self.advance(ch.len_utf8());
        Some(ch)
    }
    pub(super) fn advance(&mut self, len: usize) {
        self.rest = &self.rest[len..];
    }
    pub(super) fn eat(&mut self, text: &str) -> bool {
        if let Some(rest) = self.rest.strip_prefix(text) {
            self.rest = rest;
            true
        } else {
            false
        }
    }
    pub(super) fn eat_while(&mut self, predicate: impl Fn(char) -> bool) {
        self.rest = self.rest.trim_start_matches(predicate);
    }
    pub(super) fn hex_digits(&mut self) -> &'src str {
        let start = self.rest;
        self.eat_while(|c| c.is_ascii_hexdigit());
        &start[..start.len() - self.rest.len()]
    }
    pub(super) fn newline(&mut self) -> bool {
        self.eat("\r\n") || self.eat("\r") || self.eat("\n")
    }

    /// Consume the body after the opening marker, including its matching close.
    pub(super) fn block_comment_body(&mut self) -> bool {
        let mut depth = 1;
        while depth > 0 {
            if self.eat("/*") {
                depth += 1;
            } else if self.eat("*/") {
                depth -= 1;
            } else if self.bump().is_none() {
                return false;
            }
        }
        true
    }
}
