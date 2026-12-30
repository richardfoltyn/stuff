use anyhow::Result;
use lsp_types::{CodeAction, CodeActionKind};
use serde_json::{Value, json};

use super::code_action_resolve::resolve_edit_for_fix_all;
use crate::session::DocumentSnapshot;
use crate::{FIX_ALL_TITLE, SOURCE_FIX_ALL_STUFF};

pub(crate) fn supports_fix_all(only: Option<&[CodeActionKind]>) -> bool {
    only.is_none_or(|kinds| {
        kinds.iter().any(|kind| {
            matches!(
                kind,
                CodeActionKind::Empty | CodeActionKind::Source | CodeActionKind::SourceFixAll
            ) || *kind == SOURCE_FIX_ALL_STUFF
        })
    })
}

pub(super) fn action_data(snapshot: &DocumentSnapshot) -> Value {
    json!({
        "uri": snapshot.uri,
        "version": snapshot.document.version(),
        "generation": snapshot.generation,
    })
}

pub(crate) fn fix_all(snapshot: &DocumentSnapshot) -> Result<Vec<CodeAction>> {
    let mut action = CodeAction {
        title: FIX_ALL_TITLE.into(),
        kind: Some(SOURCE_FIX_ALL_STUFF),
        ..Default::default()
    };
    if snapshot.capabilities.code_action_deferred_edit_resolution {
        if crate::resolve::linter(&snapshot.path)?.is_none() {
            return Ok(vec![]);
        }
        action.data = Some(action_data(snapshot));
    } else {
        action.edit = resolve_edit_for_fix_all(snapshot)?;
        if action.edit.is_none() {
            return Ok(vec![]);
        }
    }
    Ok(vec![action])
}
