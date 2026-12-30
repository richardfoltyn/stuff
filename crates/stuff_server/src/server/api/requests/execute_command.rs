use anyhow::{Result, ensure};
use lsp_types::{
    ApplyWorkspaceEditParams, ApplyWorkspaceEditRequest, ApplyWorkspaceEditResult,
    ExecuteCommandParams, Request as _, VersionedTextDocumentIdentifier, WorkspaceEdit,
};
use serde_json::Value;

use crate::{APPLY_AUTOFIX, FIX_ALL_TITLE, Server};

pub(crate) fn argument(params: ExecuteCommandParams) -> Result<VersionedTextDocumentIdentifier> {
    ensure!(
        params.command == APPLY_AUTOFIX,
        "Unknown command {}",
        params.command
    );
    let [argument] = params
        .arguments
        .unwrap_or_default()
        .try_into()
        .map_err(|_| anyhow::anyhow!("Expected one document URI and version"))?;
    Ok(serde_json::from_value(argument)?)
}

pub(crate) fn check_applied(result: Value) -> Result<()> {
    let result: ApplyWorkspaceEditResult = serde_json::from_value(result)?;
    ensure!(
        result.applied,
        "{}",
        result.failure_reason.as_deref().unwrap_or("Edit rejected")
    );
    Ok(())
}

impl Server {
    pub(in crate::server) fn apply_edit(&mut self, edit: WorkspaceEdit) -> Result<()> {
        let request = self.outgoing.register(
            ApplyWorkspaceEditRequest::METHOD.to_string(),
            ApplyWorkspaceEditParams {
                label: Some(FIX_ALL_TITLE.into()),
                edit,
                metadata: None,
            },
            ApplyWorkspaceEditRequest::METHOD,
        );
        self.connection.sender.send(request.into())?;
        Ok(())
    }
}
