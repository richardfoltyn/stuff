use ruff_text_size::{Ranged, TextLen, TextRange, TextSize};
use stuff_stata_ast::token::{TokenKind, Tokens};
use stuff_stata_trivia::CommentRanges;

#[derive(Debug)]
pub struct Indexer {
    comment_ranges: CommentRanges,
    continuation_ranges: Vec<TextRange>,
    // Physical line and suffix ranges of genuine // noqa comments.
    noqa: Vec<(TextRange, TextRange)>,
    statement_ranges: Vec<TextRange>,
    protected_ranges: Vec<TextRange>,
}

impl Indexer {
    #[must_use]
    pub fn from_tokens(tokens: &Tokens, source: &str) -> Self {
        let mut comments = Vec::new();
        let mut continuation_ranges = Vec::new();
        let mut noqa = Vec::new();
        let mut statement_ranges = Vec::new();
        let mut protected_ranges = Vec::new();
        let mut statement = None;
        for token in tokens {
            let kind = token.kind();
            if kind.is_comment() {
                comments.push(token.range());
            }
            if kind == TokenKind::Continuation {
                continuation_ranges.push(token.range());
            } else if kind == TokenKind::Comment
                && let Some(suffix) = stuff_stata_trivia::noqa_suffix(&source[token.range()][2..])
            {
                // A line comment consumes the rest of the physical line.
                // Thus these reverse scans are disjoint even in semicolon mode.
                let start = source[..token.start().to_usize()]
                    .rfind(['\n', '\r'])
                    .map_or(0, |i| i + 1);
                let line = TextRange::new(source[..start].text_len(), token.end());
                let suffix = TextRange::new(token.end() - suffix.text_len(), token.end());
                noqa.push((line, suffix));
            }
            if kind == TokenKind::Protected {
                protected_ranges.push(token.range());
                if statement.is_none() {
                    continue;
                }
            }
            if kind.is_boundary() {
                if let Some(range) = statement.take() {
                    statement_ranges.push(range);
                }
            } else if !kind.is_trivia() {
                let range = statement.get_or_insert(token.range());
                *range = range.cover(token.range());
            }
        }
        if let Some(range) = statement {
            statement_ranges.push(range);
        }
        Self {
            comment_ranges: CommentRanges::new(comments),
            continuation_ranges,
            noqa,
            statement_ranges,
            protected_ranges,
        }
    }
    #[must_use]
    pub fn comment_ranges(&self) -> &CommentRanges {
        &self.comment_ranges
    }
    #[must_use]
    pub fn continuation_ranges(&self) -> &[TextRange] {
        &self.continuation_ranges
    }
    #[must_use]
    pub fn noqa_at(&self, offset: TextSize) -> Option<TextRange> {
        let i = self.noqa.partition_point(|(line, _)| line.end() <= offset);
        let &(line, suffix) = self.noqa.get(i)?;
        line.contains(offset).then_some(suffix)
    }
    /// Returns true if the range shares at least one byte with a physical noqa line.
    #[must_use]
    pub fn intersects_noqa(&self, range: TextRange) -> bool {
        if range.is_empty() {
            return false;
        }
        let i = self
            .noqa
            .partition_point(|(line, _)| line.end() <= range.start());
        self.noqa
            .get(i)
            .is_some_and(|(line, _)| line.start() < range.end())
    }
    #[must_use]
    pub fn statement_ranges(&self) -> &[TextRange] {
        &self.statement_ranges
    }
    #[must_use]
    pub fn protected_ranges(&self) -> &[TextRange] {
        &self.protected_ranges
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stuff_stata_ast::token::Token;

    #[test]
    fn intersects_noqa_requires_shared_bytes() {
        let source = "\n// noqa\n";
        let line = TextRange::new(1.into(), 8.into());
        let tokens = Tokens::new(vec![Token::new(TokenKind::Comment, line)]);
        let index = Indexer::from_tokens(&tokens, source);

        for offset in [1, 4, 8] {
            assert!(!index.intersects_noqa(TextRange::empty(offset.into())));
        }
        assert!(!index.intersects_noqa(TextRange::up_to(line.start())));
        assert!(!index.intersects_noqa(TextRange::new(line.end(), source.text_len())));
        assert!(index.intersects_noqa(line));
    }
}
