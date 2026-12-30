use lsp_types::ClientCapabilities;

#[derive(Clone, Copy, Default)]
pub(crate) struct ResolvedClientCapabilities {
    pub(crate) code_action_deferred_edit_resolution: bool,
    pub(crate) apply_edit: bool,
    pub(crate) document_changes: bool,
}

impl ResolvedClientCapabilities {
    pub(crate) fn new(client: &ClientCapabilities) -> Self {
        let code_action = client
            .text_document
            .as_ref()
            .and_then(|doc| doc.code_action.as_ref());
        let workspace = client.workspace.as_ref();
        Self {
            code_action_deferred_edit_resolution: code_action.is_some_and(|action| {
                action.data_support == Some(true)
                    && action.resolve_support.as_ref().is_some_and(|resolve| {
                        resolve.properties.iter().any(|property| property == "edit")
                    })
            }),
            apply_edit: workspace.and_then(|w| w.apply_edit).unwrap_or_default(),
            document_changes: workspace
                .and_then(|w| w.workspace_edit.as_ref())
                .and_then(|edit| edit.document_changes)
                .unwrap_or_default(),
        }
    }
}
