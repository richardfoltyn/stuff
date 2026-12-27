use super::FormatStmt;
use crate::{
    FormatNodeRule, StataFormatContext, StataFormatter,
    builders::{Separator, piece},
    comments::{Position, leading},
};
use ruff_formatter::{FormatRefWithRule, prelude::*};
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::{ProtectedKind, Stmt, Suite};
use stuff_stata_stdlib::builtins;

pub(crate) struct FormatSuite(pub(crate) TextRange);

impl FormatRule<Suite, StataFormatContext<'_>> for FormatSuite {
    fn fmt(&self, statements: &Suite, f: &mut StataFormatter) -> FormatResult<()> {
        let top = f.context().indent_level == 0;
        let source = f.context().source();
        for (i, stmt) in statements.iter().enumerate() {
            let blank = top
                && i > 0
                && matches!(statements[i - 1], Stmt::Program(_))
                && (matches!(stmt, Stmt::Program(_))
                    || matches!(stmt, Stmt::Command(c) if builtins::command(&source[c.name]) == Some("program")
                        && c.subcommand.is_some_and(|s| &source[s] == "drop")
                        && matches!(statements.get(i+1), Some(Stmt::Program(_)))));
            leading(stmt.start(), blank, Position::Next, f)?;
            FormatStmt.fmt_fields(stmt, f)?;
        }
        // Both input data and text after exit can extend through EOF.
        // Even a terminal newline would change their protected bytes.
        if statements
            .last()
            .and_then(super::protected)
            .is_some_and(|p| {
                matches!(p.kind, ProtectedKind::Input | ProtectedKind::Exit) && p.end.is_none()
            })
        {
            return Ok(());
        }
        leading(
            self.0.end(),
            false,
            if top {
                Position::EndOfFile
            } else {
                Position::Closing
            },
            f,
        )
    }
}

pub(super) fn block(body: &Suite, end: TextRange, f: &mut StataFormatter) -> FormatResult<()> {
    let range = TextRange::new(f.context().cursor, end.start());
    let nested = FormatRefWithRule::new(body, FormatSuite(range));
    f.context_mut().indent_level += 1;
    indent(&nested).fmt(f)?;
    f.context_mut().indent_level -= 1;
    // A hard break on a fresh line resets Ruff's pending indentation for
    // the closing keyword, without emitting another newline.
    let tail = f.context().source()[range].trim_end_matches([' ', '\t']);
    if !f.context().comments.suppressed(end.start())
        && (tail.ends_with('\n') || f.context().newline == "\r" && tail.ends_with('\r'))
    {
        hard_line_break().fmt(f)?;
    }
    piece(end, Separator::Keep, f)
}
