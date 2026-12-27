use super::FormatStmt;
use crate::{
    FormatNodeRule, StataFormatContext, StataFormatter, comments::leading, verbatim::verbatim,
};
use ruff_formatter::{FormatRefWithRule, prelude::*};
use ruff_text_size::{Ranged, TextLen, TextRange, TextSize};
use stuff_stata_ast::Suite;

pub(crate) struct FormatSuite(pub(crate) TextRange);

impl FormatRule<Suite, StataFormatContext<'_>> for FormatSuite {
    fn fmt(&self, statements: &Suite, f: &mut StataFormatter) -> FormatResult<()> {
        let mut cursor = self.0.start();
        for stmt in statements {
            let start = comments(TextRange::new(cursor, stmt.start()), f)?;
            leading(start, stmt.start(), f)?;
            FormatStmt.fmt_fields(stmt, f)?;
            cursor = stmt.end();
        }
        let start = comments(TextRange::new(cursor, self.0.end()), f)?;
        verbatim(TextRange::new(start, self.0.end()), f);
        Ok(())
    }
}

fn comments(gap: TextRange, f: &mut StataFormatter) -> FormatResult<TextSize> {
    let mut cursor = gap.start();
    for &range in f.context().comments.in_gap(gap) {
        // Stata's `which` only reports *! metadata starting in column one.
        // Preserve the gap so that we neither hide nor promote these comments.
        if f.context().source()[range].starts_with("*!") {
            verbatim(TextRange::new(cursor, range.end()), f);
        } else {
            leading(cursor, range.start(), f)?;
            verbatim(range, f);
        }
        cursor = range.end();
    }
    Ok(cursor)
}

pub(super) fn block(
    header: TextRange,
    body: &Suite,
    end: TextRange,
    f: &mut StataFormatter,
) -> FormatResult<()> {
    verbatim(header, f);
    // Keep the closing line break outside the indent so the closing token
    // receives the enclosing suite's indentation.
    let gap = &f.context().source()[TextRange::new(header.end(), end.start())];
    let trimmed = gap.trim_end_matches([' ', '\t']);
    let split = if trimmed.ends_with(['\n', '\r']) {
        header.end() + trimmed[..trimmed.len() - 1].text_len()
    } else {
        end.start()
    };
    let nested = FormatRefWithRule::new(body, FormatSuite(TextRange::new(header.end(), split)));
    f.context_mut().indent_level += 1;
    indent(&nested).fmt(f)?;
    f.context_mut().indent_level -= 1;
    leading(split, end.start(), f)?;
    verbatim(end, f);
    Ok(())
}
