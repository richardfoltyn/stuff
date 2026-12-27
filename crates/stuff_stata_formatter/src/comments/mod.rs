use crate::{StataFormatter, verbatim::verbatim};
use ruff_formatter::{FormatOptions, prelude::*};
use ruff_text_size::{TextLen, TextRange, TextSize};
use stuff_stata_index::Indexer;

/// Statement interiors own all comments within their spans. Attach each
/// remaining comment to its containing suite, including comment-only suites.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Comments<'a>(&'a Indexer);

impl<'a> Comments<'a> {
    pub(crate) fn new(trivia: &'a Indexer) -> Self {
        Self(trivia)
    }

    pub(crate) fn in_gap(self, range: TextRange) -> &'a [TextRange] {
        self.0.comment_ranges().comments_in_range(range)
    }
}

/// Emit the gap up to the next statement or comment. Only replace whitespace
/// when the target starts its physical line. Semicolons never imply a break.
pub(crate) fn leading(start: TextSize, end: TextSize, f: &mut StataFormatter) -> FormatResult<()> {
    let source = f.context().source();
    let gap = &source[TextRange::new(start, end)];
    let prefix = gap.trim_end_matches([' ', '\t']);
    let at_start = start == TextSize::default() && (prefix.is_empty() || prefix == "\u{feff}");
    if !at_start && !prefix.ends_with(['\n', '\r']) {
        verbatim(TextRange::new(start, end), f);
        return Ok(());
    }
    verbatim(TextRange::at(start, prefix.text_len()), f);
    if prefix.ends_with('\n') {
        // A hard break on an already empty line sets the printer's pending
        // indentation without adding a second newline.
        hard_line_break().fmt(f)?;
    } else if prefix.ends_with('\r') {
        // A bare CR does not reset Ruff's printer column.
        let level = f.context().indent_level;
        let indent = if f.options().indent_style().is_tab() {
            "\t".repeat(level)
        } else {
            " ".repeat(level * f.options().indent_width().value() as usize)
        };
        text(&indent).fmt(f)?;
    }
    Ok(())
}
