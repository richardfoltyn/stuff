use anyhow::{Result, ensure};
use crossbeam_channel::{select_biased, unbounded};
use lsp_server::Message;
use lsp_types::{
    DocumentFormattingRequest, ExitNotification, Notification as _, RegistrationRequest,
    Request as _,
};
use serde_json::json;

use super::{Server, api};

impl Server {
    pub(super) fn main_loop(&mut self) -> Result<()> {
        if self.dynamic_formatting {
            let registration = self.outgoing.register(
                RegistrationRequest::METHOD.to_string(),
                json!({
                    "registrations": [{
                        "id": "stuff-server-format",
                        "method": DocumentFormattingRequest::METHOD.as_str(),
                        "registerOptions": {
                            "documentSelector": [{"language":"stata", "scheme":"file", "pattern":"**/*.{do,ado}"}]
                        }
                    }]
                }),
                RegistrationRequest::METHOD,
            );
            self.connection.sender.send(registration.into())?;
        }
        std::thread::scope(|scope| {
            let (jobs, worker) = unbounded();
            let (results, completed) = unbounded();
            std::thread::Builder::new()
                .name("stuff:document".to_owned())
                .spawn_scoped(scope, move || api::document_worker(&worker, &results))?;
            loop {
                // Prioritize changes and cancellations already waiting on the transport.
                select_biased! {
                    recv(self.connection.receiver) -> message => match message? {
                        Message::Request(request) => self.request(request, &jobs)?,
                        Message::Notification(notification) => {
                            if notification.method == ExitNotification::METHOD.as_str() {
                                ensure!(self.shutdown_requested, "Received exit before shutdown");
                                return Ok(());
                            }
                            if !self.shutdown_requested && let Err(err) = self.notification(notification) {
                                eprintln!("Invalid LSP notification: {err:#}");
                            }
                        }
                        Message::Response(response) => self.response(response),
                    },
                    recv(completed) -> result => self.complete(result?)?,
                }
            }
        })
    }
}
