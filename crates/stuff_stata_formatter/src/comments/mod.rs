mod format;
pub(crate) use format::{Position, between, leading};
use ruff_text_size::{Ranged, TextRange, TextSize};
use stuff_stata_ast::token::{TokenKind, Tokens};
use stuff_stata_index::Indexer;

/// Statement interiors own all comments within their spans. Attach each
/// remaining comment to its containing suite, including comment-only suites.
#[derive(Debug)]
pub(crate) struct Comments<'a> {
    index: &'a Indexer,
    suppressed: Vec<TextRange>,
    pub(crate) off_at_eof: bool,
}

impl<'a> Comments<'a> {
    pub(crate) fn from_tokens(index: &'a Indexer, tokens: &Tokens, source: &str) -> Self {
        let mut suppressed = Vec::new();
        let mut off = None;
        let statements = index.statement_ranges();
        let preceding = |offset| {
            let i = statements.partition_point(|stmt| stmt.start() < offset);
            statements[..i].last().copied()
        };
        for token in tokens
            .iter()
            .filter(|t| matches!(t.kind(), TokenKind::StarComment | TokenKind::Comment))
        {
            let raw = &source[token.range()];
            let directive = if raw.starts_with("*!") {
                None
            } else if let Some(action) = raw
                .strip_prefix("//")
                .and_then(stuff_stata_index::format_directive)
            {
                Some(action)
            } else {
                continue;
            };
            let previous = preceding(token.start());
            if previous.is_some_and(|stmt| stmt.end() > token.start()) {
                continue;
            }
            let line = line_start(source, token.start());
            let own = source[TextRange::new(line, token.start())]
                .trim_start_matches('\u{feff}')
                .trim()
                .is_empty();
            let Some(action) = directive else {
                // Preserve the entire prefix of the metadata line, including
                // any statement that started earlier and terminates on it.
                if !own && off.is_none() {
                    let start = preceding(line)
                        .filter(|stmt| open_at(tokens, *stmt, line))
                        .map_or(line, TextRange::start);
                    suppressed.push(TextRange::new(start, token.end()));
                }
                continue;
            };
            if own && previous.is_some_and(|stmt| open_at(tokens, stmt, token.start())) {
                continue;
            }
            match (action, own, off) {
                ("off", true, None) => off = Some(line),
                ("on", true, Some(start)) => {
                    suppressed.push(TextRange::new(start, token.end()));
                    off = None;
                }
                ("skip", false, None) => {
                    let Some(stmt) = previous else {
                        continue;
                    };
                    if !attached(tokens, TextRange::new(stmt.end(), token.start())) {
                        continue;
                    }
                    let start = line_start(source, stmt.start());
                    // A preceding semicolon-delimited statement on the same line
                    // remains eligible for formatting.
                    let start = if source[TextRange::new(start, stmt.start())]
                        .trim()
                        .is_empty()
                    {
                        start
                    } else {
                        stmt.start()
                    };
                    suppressed.push(TextRange::new(start, token.end()));
                }
                _ => {}
            }
        }
        if let Some(start) = off {
            suppressed.push(TextRange::new(
                start,
                TextSize::try_from(source.len()).unwrap(),
            ));
        }
        Self {
            index,
            suppressed,
            off_at_eof: off.is_some(),
        }
    }

    pub(crate) fn suppressed(&self, offset: TextSize) -> bool {
        let i = self.suppressed.partition_point(|r| r.end() <= offset);
        self.suppressed.get(i).is_some_and(|r| r.contains(offset))
    }

    pub(crate) fn intersects_noqa(&self, range: TextRange) -> bool {
        self.index.intersects_noqa(range)
    }

    pub(crate) fn in_gap(&self, range: TextRange) -> &'a [TextRange] {
        self.index.comment_ranges().comments_in_range(range)
    }

    pub(crate) fn suppressed_ranges(&self) -> &[TextRange] {
        &self.suppressed
    }
}

// Indexed ranges stop at the last code token. Trailing trivia, including
// continued lines, still belongs to the statement until its terminator.
fn open_at(tokens: &Tokens, stmt: TextRange, offset: TextSize) -> bool {
    stmt.end() >= offset
        || tokens
            .in_range(TextRange::new(stmt.end(), offset))
            .iter()
            .all(|token| token.kind().is_trivia())
}

// A block comment may span physical lines without ending a statement.
// In semicolon mode allow a terminator on a later line, but do not reach
// back over the newline after a terminator to suppress an earlier command.
fn attached(tokens: &Tokens, gap: TextRange) -> bool {
    let mut terminated = false;
    for token in tokens.in_range(gap) {
        match token.kind() {
            TokenKind::Whitespace | TokenKind::BlockComment | TokenKind::Continuation => {}
            TokenKind::NonLogicalNewline if !terminated => {}
            TokenKind::Semicolon if !terminated => terminated = true,
            _ => return false,
        }
    }
    true
}

fn line_start(source: &str, offset: TextSize) -> TextSize {
    let line = source[..offset.to_usize()]
        .rfind(['\n', '\r'])
        .map_or(0, |i| i + 1);
    TextSize::try_from(line).unwrap()
}
