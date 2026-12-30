use anyhow::Result;
use lsp_types::TextEdit;
use stuff_linter::{linter::lint_fix, settings::flags::Noqa};

use crate::session::DocumentSnapshot;

pub(crate) fn fix_all(snapshot: &DocumentSnapshot) -> Result<Option<TextEdit>> {
    let Some((settings, unsafe_fixes)) = crate::resolve::linter(&snapshot.path)? else {
        return Ok(None);
    };
    let source = snapshot.document.contents();
    // Let the CLI's iterative fixer handle overlapping fixes and validate every pass.
    let fixed = lint_fix(
        &snapshot.path,
        Noqa::Enabled,
        unsafe_fixes,
        &settings,
        source,
    )?;
    if fixed.result.has_invalid_syntax() || fixed.transformed == source {
        return Ok(None);
    }
    Ok(Some(
        snapshot
            .document
            .edit(&fixed.transformed, snapshot.encoding),
    ))
}
