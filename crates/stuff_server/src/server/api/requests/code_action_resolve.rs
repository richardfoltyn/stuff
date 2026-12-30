use anyhow::{Result, ensure};
use lsp_types::{
    CodeAction, DocumentChange, Edit, OptionalVersionedTextDocumentIdentifier, TextDocumentEdit,
    TextDocumentIdentifier, Uri, WorkspaceEdit,
};

use super::code_action::action_data;
use crate::{SOURCE_FIX_ALL_STUFF, session::DocumentSnapshot};

pub(crate) fn document_uri(action: &CodeAction) -> Result<Uri> {
    ensure!(
        action.kind == Some(SOURCE_FIX_ALL_STUFF) && action.command.is_none(),
        "Expected a Stuff Fix All action"
    );
    let data = action
        .data
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("Missing action data"))?;
    Ok(serde_json::from_value(data["uri"].clone())?)
}

pub(crate) fn resolve(snapshot: &DocumentSnapshot, action: &mut CodeAction) -> Result<()> {
    // Reopening a URI may reuse a version. Require the original open document too.
    if action.data.as_ref() == Some(&action_data(snapshot)) {
        action.edit = resolve_edit_for_fix_all(snapshot)?;
    }
    Ok(())
}

pub(crate) fn resolve_edit_for_fix_all(
    snapshot: &DocumentSnapshot,
) -> Result<Option<WorkspaceEdit>> {
    let Some(edit) = crate::fix::fix_all(snapshot)? else {
        return Ok(None);
    };
    let uri = snapshot.uri.clone();
    let mut workspace_edit = WorkspaceEdit::default();
    if snapshot.capabilities.document_changes {
        let document = TextDocumentEdit {
            text_document: OptionalVersionedTextDocumentIdentifier {
                text_document_identifier: TextDocumentIdentifier { uri },
                version: Some(snapshot.document.version()),
            },
            edits: vec![Edit::TextEdit(edit)],
        };
        workspace_edit.document_changes = Some(vec![DocumentChange::TextDocumentEdit(document)]);
    } else {
        workspace_edit.changes = Some([(uri, vec![edit])].into());
    }
    Ok(Some(workspace_edit))
}
