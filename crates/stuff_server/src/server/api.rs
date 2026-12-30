mod notifications;
mod requests {
    pub(super) mod format;
}

use std::sync::{Arc, Weak};

use anyhow::Result;
use crossbeam_channel::{Receiver, Sender};
use lsp_server::{ErrorCode, Request, RequestId, Response};
use lsp_types::{
    DocumentFormattingParams, DocumentFormattingRequest, LspRequestMethod, Request as _,
    ShutdownRequest,
};

use crate::Server;
use crate::session::DocumentSnapshot;

pub(super) type Job = (RequestId, Weak<DocumentSnapshot>);
pub(super) type Completion = (Arc<DocumentSnapshot>, Response);

/// Keep the protocol loop responsive during parsing and configuration I/O.
pub(super) fn format_worker(jobs: &Receiver<Job>, results: &Sender<Completion>) {
    for (id, snapshot) in jobs {
        // The last strong reference disappears when a queued request is cancelled.
        let Some(snapshot) = snapshot.upgrade() else {
            continue;
        };
        let response =
            match std::panic::catch_unwind(|| requests::format::format_document(&snapshot)) {
                Ok(Ok(edits)) => Response::new_ok(id, edits),
                Ok(Err(err)) => {
                    Response::new_err(id, ErrorCode::RequestFailed as i32, format!("{err:#}"))
                }
                Err(_) => Response::new_err(
                    id,
                    ErrorCode::InternalError as i32,
                    "Formatter panicked".to_owned(),
                ),
            };
        if results.send((snapshot, response)).is_err() {
            break;
        }
    }
}

impl Server {
    pub(super) fn request(&mut self, request: Request, jobs: &Sender<Job>) -> Result<()> {
        let Request { id, method, params } = request;
        let response = match LspRequestMethod::from(method.as_str()) {
            _ if self.shutdown_requested => Response::new_err(
                id,
                ErrorCode::InvalidRequest as i32,
                "Shutdown already requested".to_owned(),
            ),
            ShutdownRequest::METHOD => {
                self.shutdown_requested = true;
                for pending in self.session.shutdown() {
                    self.connection.sender.send(pending.into())?;
                }
                Response::new_ok(id, ())
            }
            DocumentFormattingRequest::METHOD => {
                let params = serde_json::from_value::<DocumentFormattingParams>(params);
                match params {
                    Ok(params) => {
                        if let Some(snapshot) = self
                            .session
                            .take_snapshot(id.clone(), params.text_document.uri)
                        {
                            jobs.send((id, Arc::downgrade(&snapshot)))?;
                            return Ok(());
                        }
                        Response::new_ok(id, ())
                    }
                    Err(err) => {
                        Response::new_err(id, ErrorCode::InvalidParams as i32, err.to_string())
                    }
                }
            }
            _ => Response::new_err(
                id,
                ErrorCode::MethodNotFound as i32,
                format!("Unknown request: {method}"),
            ),
        };
        self.connection.sender.send(response.into())?;
        Ok(())
    }
}
