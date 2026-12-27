use ruff_text_size::{Ranged, TextRange, TextSize};
use stuff_stata_ast::token::{TokenKind, Tokens};
use stuff_stata_trivia::CommentRanges;

#[derive(Debug)]
pub struct Indexer {
    comment_ranges: CommentRanges,
    continuation_ranges: Vec<TextRange>,
    continuation_lines: Vec<TextSize>,
    statement_ranges: Vec<TextRange>,
    protected_ranges: Vec<TextRange>,
}

impl Indexer {
    #[must_use]
    pub fn from_tokens(tokens: &Tokens, source: &str) -> Self {
        let mut comments = Vec::new();
        let mut continuation_ranges = Vec::new();
        let mut continuation_lines = Vec::new();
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
                let preceding = &source[..token.start().to_usize()];
                let start = preceding.rfind(['\n', '\r']).map_or(0, |i| i + 1);
                continuation_lines
                    .push(token.start() - ruff_text_size::TextLen::text_len(&preceding[start..]));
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
            continuation_lines,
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
    pub fn continuation_line_starts(&self) -> &[TextSize] {
        &self.continuation_lines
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
