use anyhow::Result;
use lsp_types::TextEdit;

use crate::session::DocumentSnapshot;

pub(crate) fn format_document(snapshot: &DocumentSnapshot) -> Result<Option<Vec<TextEdit>>> {
    let path = &snapshot.path;
    let Some(settings) = crate::resolve::formatter(path)? else {
        return Ok(None);
    };
    let source = snapshot.document.contents();
    let Some(formatted) = crate::format::format(source, path, settings)? else {
        return Ok(None);
    };
    Ok(Some(vec![
        snapshot.document.edit(&formatted, snapshot.encoding),
    ]))
}
