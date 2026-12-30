mod capabilities;

use std::{collections::HashMap, path::PathBuf, sync::Arc};

use anyhow::{Result, ensure};
use lsp_server::{ErrorCode, RequestId, Response};
use lsp_types::{TextDocumentContentChangeEvent, TextDocumentItem, Uri};

use crate::{PositionEncoding, TextDocument};
pub(crate) use capabilities::ResolvedClientCapabilities;

pub(crate) struct Session {
    encoding: PositionEncoding,
    pub(crate) capabilities: ResolvedClientCapabilities,
    generation: u64,
    documents: HashMap<Uri, OpenDocument>,
    pending: HashMap<RequestId, Arc<DocumentSnapshot>>,
}

struct OpenDocument {
    generation: u64,
    path: PathBuf,
    text: Arc<TextDocument>,
    // Keep the client's latest version even when an edit could not be applied.
    client_version: i32,
}

impl OpenDocument {
    fn is_synchronized(&self) -> bool {
        self.client_version == self.text.version()
    }
}

pub(crate) struct DocumentSnapshot {
    pub(crate) generation: u64,
    pub(crate) capabilities: ResolvedClientCapabilities,
    pub(crate) uri: Uri,
    pub(crate) path: PathBuf,
    pub(crate) document: Arc<TextDocument>,
    pub(crate) encoding: PositionEncoding,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum RequestStatus {
    Cancelled,
    Stale,
    Current,
}

impl Session {
    pub(crate) fn new(
        encoding: PositionEncoding,
        capabilities: ResolvedClientCapabilities,
    ) -> Self {
        Self {
            encoding,
            capabilities,
            generation: 0,
            documents: HashMap::new(),
            pending: HashMap::new(),
        }
    }

    pub(crate) fn open_text_document(&mut self, item: TextDocumentItem) {
        let TextDocumentItem {
            uri,
            language_id,
            text,
            version,
        } = item;
        self.close_document(&uri);
        if language_id.as_str() != "stata"
            || uri.scheme() != "file"
            || uri.host_str().is_some()
            || uri.query().is_some()
            || uri.fragment().is_some()
        {
            return;
        }
        let Ok(path) = uri.to_file_path() else { return };
        if !matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("do" | "ado")
        ) {
            return;
        }
        // A deferred action may outlive this open document and its version number.
        self.generation += 1;
        self.documents.insert(
            uri,
            OpenDocument {
                generation: self.generation,
                path,
                text: Arc::new(TextDocument::new(text, version)),
                client_version: version,
            },
        );
    }

    pub(crate) fn update_text_document(
        &mut self,
        uri: &Uri,
        changes: Vec<TextDocumentContentChangeEvent>,
        version: i32,
    ) -> Result<()> {
        let Some(open) = self.documents.get_mut(uri) else {
            return Ok(());
        };
        if version <= open.client_version {
            return Ok(());
        }
        let synchronized = open.is_synchronized();
        open.client_version = version;
        // After a malformed edit, wait for a full copy before resuming.
        ensure!(
            synchronized
                || matches!(
                    changes.first(),
                    Some(TextDocumentContentChangeEvent::TextDocumentContentChangeWholeDocument(_))
                ),
            "Waiting for a full replacement of {uri}"
        );
        Arc::make_mut(&mut open.text).apply_changes(changes, version, self.encoding)
    }

    pub(crate) fn invalidate_document(&mut self, uri: &Uri, version: i32) {
        if let Some(open) = self.documents.get_mut(uri) {
            open.client_version = open.client_version.max(version);
        }
    }

    pub(crate) fn close_document(&mut self, uri: &Uri) {
        self.documents.remove(uri);
    }

    pub(crate) fn take_snapshot(
        &mut self,
        id: RequestId,
        uri: Uri,
    ) -> Option<Arc<DocumentSnapshot>> {
        let open = self
            .documents
            .get(&uri)
            .filter(|open| open.is_synchronized())?;
        let snapshot = Arc::new(DocumentSnapshot {
            generation: open.generation,
            capabilities: self.capabilities,
            uri,
            path: open.path.clone(),
            document: open.text.clone(),
            encoding: self.encoding,
        });
        self.pending.insert(id, snapshot.clone());
        Some(snapshot)
    }

    pub(crate) fn cancel(&mut self, id: RequestId) -> Option<Response> {
        self.pending.remove(&id)?;
        Some(Response::new_err(
            id,
            ErrorCode::RequestCanceled as i32,
            "Request cancelled".to_owned(),
        ))
    }

    pub(crate) fn shutdown(&mut self) -> impl Iterator<Item = Response> + '_ {
        self.pending.drain().map(|(id, _)| Response::new_ok(id, ()))
    }

    pub(crate) fn complete(
        &mut self,
        snapshot: &Arc<DocumentSnapshot>,
        id: &RequestId,
    ) -> RequestStatus {
        // A cancelled request ID can already belong to a newer request.
        if !self
            .pending
            .get(id)
            .is_some_and(|job| Arc::ptr_eq(job, snapshot))
        {
            return RequestStatus::Cancelled;
        }
        self.pending.remove(id);
        // Closing and reopening a document can reuse its version number.
        if self.documents.get(&snapshot.uri).is_some_and(|open| {
            open.is_synchronized() && Arc::ptr_eq(&open.text, &snapshot.document)
        }) {
            RequestStatus::Current
        } else {
            RequestStatus::Stale
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lsp_types::TextDocumentContentChangeWholeDocument;

    fn open() -> (Session, TextDocumentItem) {
        let uri = Uri::from_file_path(std::env::temp_dir().join("demo.do")).unwrap();
        let item = TextDocumentItem::new(uri, "stata".into(), 1, "gen x=1".into());
        let mut session = Session::new(
            PositionEncoding::UTF16,
            ResolvedClientCapabilities::default(),
        );
        session.open_text_document(item.clone());
        (session, item)
    }

    #[test]
    fn stale_after_change_or_reopen() {
        let (mut session, item) = open();
        let uri = item.uri.clone();
        let snapshot = session.take_snapshot(1.into(), uri.clone()).unwrap();
        session.close_document(&uri);
        session.open_text_document(item);
        assert_eq!(session.complete(&snapshot, &1.into()), RequestStatus::Stale);

        let snapshot = session.take_snapshot(2.into(), uri.clone()).unwrap();
        let change = TextDocumentContentChangeWholeDocument::new("display 1".into());
        session
            .update_text_document(&uri, vec![change.into()], 2)
            .unwrap();
        assert_eq!(session.complete(&snapshot, &2.into()), RequestStatus::Stale);
    }

    #[test]
    fn cancelled_response_cannot_consume_reused_id() {
        let (mut session, item) = open();
        let id = RequestId::from("fmt".to_owned());
        let first = session.take_snapshot(id.clone(), item.uri.clone()).unwrap();
        let cancelled = session.cancel(id.clone()).unwrap();
        assert_eq!(
            cancelled.response_result.unwrap_err().code,
            ErrorCode::RequestCanceled as i32
        );
        assert!(session.cancel(id.clone()).is_none());
        let next = session.take_snapshot(id.clone(), item.uri).unwrap();
        assert_eq!(session.complete(&first, &id), RequestStatus::Cancelled);
        assert_eq!(session.complete(&next, &id), RequestStatus::Current);
    }
}
