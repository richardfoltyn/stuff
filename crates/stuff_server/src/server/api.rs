mod notifications;
mod requests {
    pub(super) mod code_action;
    pub(super) mod code_action_resolve;
    pub(super) mod execute_command;
    pub(super) mod format;
}

use std::sync::{Arc, Weak};

use anyhow::Result;
use crossbeam_channel::{Receiver, Sender};
use lsp_server::{ErrorCode, Request, RequestId, Response};
use lsp_types::{
    ApplyWorkspaceEditRequest, CodeAction, CodeActionParams, CodeActionRequest,
    CodeActionResolveRequest, DocumentFormattingParams, DocumentFormattingRequest,
    ExecuteCommandRequest, LspRequestMethod, Request as _, ShutdownRequest, Uri, WorkspaceEdit,
};
use serde_json::Value;

use crate::Server;
use crate::session::{DocumentSnapshot, RequestStatus};

pub(super) struct Job {
    id: RequestId,
    snapshot: Weak<DocumentSnapshot>,
    operation: Operation,
}

enum Operation {
    Format,
    CodeAction,
    Resolve(Box<CodeAction>),
    ApplyAutofix(i32),
}

pub(super) struct Completion {
    snapshot: Arc<DocumentSnapshot>,
    response: Response,
    operation: Operation,
    edit: Option<WorkspaceEdit>,
}

impl Operation {
    fn parse(method: LspRequestMethod, params: Value) -> Result<Option<(Uri, Self)>> {
        match method {
            DocumentFormattingRequest::METHOD => {
                let params: DocumentFormattingParams = serde_json::from_value(params)?;
                Ok(Some((params.text_document.uri, Self::Format)))
            }
            CodeActionRequest::METHOD => {
                let params: CodeActionParams = serde_json::from_value(params)?;
                if !requests::code_action::supports_fix_all(params.context.only.as_deref()) {
                    return Ok(None);
                }
                Ok(Some((params.text_document.uri, Self::CodeAction)))
            }
            CodeActionResolveRequest::METHOD => {
                let mut action: CodeAction = serde_json::from_value(params)?;
                let uri = requests::code_action_resolve::document_uri(&action)?;
                action.edit = None;
                Ok(Some((uri, Self::Resolve(Box::new(action)))))
            }
            ExecuteCommandRequest::METHOD => {
                let argument =
                    requests::execute_command::argument(serde_json::from_value(params)?)?;
                Ok(Some((
                    argument.text_document_identifier.uri,
                    Self::ApplyAutofix(argument.version),
                )))
            }
            _ => unreachable!("unsupported requests are filtered before parsing"),
        }
    }

    fn empty_response(self, id: RequestId) -> Response {
        if let Self::Resolve(action) = self {
            Response::new_ok(id, action)
        } else {
            Response::new_ok(id, ())
        }
    }

    fn run(&self, snapshot: &DocumentSnapshot) -> Result<(Value, Option<WorkspaceEdit>)> {
        let value = match self {
            Self::Format => serde_json::to_value(requests::format::format_document(snapshot)?)?,
            Self::CodeAction => serde_json::to_value(requests::code_action::fix_all(snapshot)?)?,
            Self::Resolve(action) => {
                let mut action = action.clone();
                requests::code_action_resolve::resolve(snapshot, &mut action)?;
                serde_json::to_value(action)?
            }
            Self::ApplyAutofix(version) => {
                if snapshot.document.version() == *version {
                    return Ok((
                        Value::Null,
                        requests::code_action_resolve::resolve_edit_for_fix_all(snapshot)?,
                    ));
                }
                Value::Null
            }
        };
        Ok((value, None))
    }
}

/// Keep the protocol loop responsive during parsing and configuration I/O.
pub(super) fn document_worker(jobs: &Receiver<Job>, results: &Sender<Completion>) {
    for Job {
        id,
        snapshot,
        operation,
    } in jobs
    {
        // The last strong reference disappears when a queued request is cancelled.
        let Some(snapshot) = snapshot.upgrade() else {
            continue;
        };
        let (response, edit) = match std::panic::catch_unwind(|| operation.run(&snapshot)) {
            Ok(Ok((value, edit))) => (
                Response {
                    id,
                    response_result: Ok(value),
                },
                edit,
            ),
            Ok(Err(err)) => (
                Response::new_err(id, ErrorCode::RequestFailed as i32, format!("{err:#}")),
                None,
            ),
            Err(_) => (
                Response::new_err(
                    id,
                    ErrorCode::InternalError as i32,
                    "Document request panicked".into(),
                ),
                None,
            ),
        };
        if results
            .send(Completion {
                snapshot,
                response,
                operation,
                edit,
            })
            .is_err()
        {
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
            method @ (DocumentFormattingRequest::METHOD
            | CodeActionRequest::METHOD
            | CodeActionResolveRequest::METHOD
            | ExecuteCommandRequest::METHOD) => match Operation::parse(method, params) {
                Ok(Some((_, Operation::ApplyAutofix(_))))
                    if !self.session.capabilities.apply_edit =>
                {
                    Response::new_err(
                        id,
                        ErrorCode::RequestFailed as i32,
                        "The client does not support workspace/applyEdit".into(),
                    )
                }
                Ok(Some((uri, operation))) => {
                    if let Some(snapshot) = self.session.take_snapshot(id.clone(), uri) {
                        jobs.send(Job {
                            id,
                            snapshot: Arc::downgrade(&snapshot),
                            operation,
                        })?;
                        return Ok(());
                    }
                    operation.empty_response(id)
                }
                Ok(None) => Response::new_ok(id, Vec::<CodeAction>::new()),
                Err(err) => Response::new_err(id, ErrorCode::InvalidParams as i32, err.to_string()),
            },
            _ => Response::new_err(
                id,
                ErrorCode::MethodNotFound as i32,
                format!("Unknown request: {method}"),
            ),
        };
        self.connection.sender.send(response.into())?;
        Ok(())
    }

    pub(super) fn complete(&mut self, completion: Completion) -> Result<()> {
        let Completion {
            snapshot,
            operation,
            response,
            edit,
        } = completion;
        let response = match self.session.complete(&snapshot, &response.id) {
            RequestStatus::Cancelled => return Ok(()),
            RequestStatus::Stale => operation.empty_response(response.id),
            RequestStatus::Current => {
                // Check cancellation and freshness before requesting any client-side change.
                if let Some(edit) = edit {
                    self.apply_edit(edit)?;
                }
                response
            }
        };
        self.connection.sender.send(response.into())?;
        Ok(())
    }

    pub(super) fn response(&mut self, response: Response) {
        let Some(method) = self.outgoing.complete(response.id) else {
            return;
        };
        match response.response_result {
            Err(error) => eprintln!("{method} failed: {}", error.message),
            Ok(result) if method == ApplyWorkspaceEditRequest::METHOD => {
                if let Err(error) = requests::execute_command::check_applied(result) {
                    eprintln!("{method} failed: {error}");
                }
            }
            Ok(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        PositionEncoding,
        session::{ResolvedClientCapabilities, Session},
    };
    use crossbeam_channel::unbounded;
    use lsp_server::{Connection, Message, Notification, ReqQueue};
    use lsp_types::TextDocumentItem;
    use serde_json::json;

    #[test]
    fn cancelled_and_stale_commands_never_send_apply_edit() {
        let temp = tempfile::tempdir().unwrap();
        let uri = Uri::from_file_path(temp.path().join("buffer.do")).unwrap();
        let item = TextDocumentItem::new(uri.clone(), "stata".into(), 1, "gen x=1\n".into());
        let (connection, client) = Connection::memory();
        let mut server = Server {
            connection,
            outgoing: ReqQueue::<(), _>::default().outgoing,
            session: Session::new(
                PositionEncoding::UTF16,
                ResolvedClientCapabilities {
                    apply_edit: true,
                    ..Default::default()
                },
            ),
            dynamic_formatting: false,
            shutdown_requested: false,
        };
        server.session.open_text_document(item.clone());
        for cancel in [true, false] {
            let (jobs, worker) = unbounded();
            let (results, completed) = unbounded();
            let request = Request::new(
                1.into(),
                "workspace/executeCommand".into(),
                json!({
                    "command":"stuff.applyAutofix", "arguments":[{"uri":uri,"version":1}]
                }),
            );
            server.request(request, &jobs).unwrap();
            drop(jobs);
            document_worker(&worker, &results);
            let result = completed.try_recv().unwrap();
            assert!(result.edit.is_some());

            // Deliver the notification after the worker finishes, before dispatch.
            if cancel {
                server
                    .notification(Notification::new("$/cancelRequest".into(), json!({"id":1})))
                    .unwrap();
            } else {
                server.session.close_document(&uri);
                server.session.open_text_document(item.clone());
            }
            server.complete(result).unwrap();
            let Message::Response(response) = client.receiver.try_recv().unwrap() else {
                panic!("Unexpected workspace/applyEdit");
            };
            assert!(client.receiver.is_empty());
            if cancel {
                assert_eq!(
                    response.response_result.unwrap_err().code,
                    ErrorCode::RequestCanceled as i32
                );
            } else {
                assert_eq!(response.response_result.unwrap(), Value::Null);
            }
        }
    }
}
