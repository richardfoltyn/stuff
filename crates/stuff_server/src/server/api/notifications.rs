use anyhow::{Context, Result};
use lsp_server::Notification;
use lsp_types::{
    CancelNotification, CancelParams, DidChangeTextDocumentNotification,
    DidCloseTextDocumentNotification, DidCloseTextDocumentParams, DidOpenTextDocumentNotification,
    DidOpenTextDocumentParams, Id, LspNotificationMethod, Notification as _,
    TextDocumentContentChangeEvent, TextDocumentContentChangePartial,
    TextDocumentContentChangeWholeDocument, VersionedTextDocumentIdentifier,
};
use serde_json::Value;

use crate::Server;

impl Server {
    pub(in crate::server) fn notification(&mut self, notification: Notification) -> Result<()> {
        let Notification { method, mut params } = notification;
        match LspNotificationMethod::from(method.as_str()) {
            DidOpenTextDocumentNotification::METHOD => {
                let open: DidOpenTextDocumentParams = serde_json::from_value(params)?;
                self.session.open_text_document(open.text_document);
            }
            DidChangeTextDocumentNotification::METHOD => {
                let id: VersionedTextDocumentIdentifier =
                    serde_json::from_value(params["textDocument"].clone())?;
                let uri = &id.text_document_identifier.uri;
                let changes = content_changes(&mut params)
                    .inspect_err(|_| self.session.invalidate_document(uri, id.version))?;
                self.session
                    .update_text_document(uri, changes, id.version)?;
            }
            DidCloseTextDocumentNotification::METHOD => {
                let close: DidCloseTextDocumentParams = serde_json::from_value(params)?;
                self.session.close_document(&close.text_document.uri);
            }
            CancelNotification::METHOD => {
                let cancel: CancelParams = serde_json::from_value(params)?;
                let id = match cancel.id {
                    Id::Int(id) => id.into(),
                    Id::String(id) => id.into(),
                };
                if let Some(response) = self.session.cancel(id) {
                    self.connection.sender.send(response.into())?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

// The generated untagged enum accepts a malformed range as a full replacement.
// Require the partial variant whenever the client provided a range.
fn content_changes(params: &mut Value) -> Result<Vec<TextDocumentContentChangeEvent>> {
    let changes = params
        .get_mut("contentChanges")
        .and_then(Value::as_array_mut)
        .context("Missing contentChanges")?;
    changes
        .drain(..)
        .map(|change| {
            if change.get("range").is_some() {
                let edit: TextDocumentContentChangePartial = serde_json::from_value(change)?;
                Ok(edit.into())
            } else {
                let edit: TextDocumentContentChangeWholeDocument = serde_json::from_value(change)?;
                Ok(edit.into())
            }
        })
        .collect()
}
