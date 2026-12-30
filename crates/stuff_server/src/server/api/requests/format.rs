use anyhow::Result;
use lsp_types::TextEdit;
use ruff_source_file::LineIndex;

use crate::edit::{Replacement, ToRangeExt};
use crate::session::DocumentSnapshot;

pub(crate) fn format_document(snapshot: &DocumentSnapshot) -> Result<Option<Vec<TextEdit>>> {
    let path = &snapshot.path;
    let Some(settings) = crate::resolve::resolve(path)? else {
        return Ok(None);
    };
    let source = snapshot.document.contents();
    let Some(formatted) = crate::format::format(source, path, settings)? else {
        return Ok(None);
    };
    let index = snapshot.document.index();
    let replacement = Replacement::between(
        source,
        index.line_starts(),
        &formatted,
        LineIndex::from_source_text(&formatted).line_starts(),
    );
    Ok(Some(vec![TextEdit {
        range: replacement
            .source_range
            .to_range(source, index, snapshot.encoding),
        new_text: formatted[replacement.modified_range].to_owned(),
    }]))
}
