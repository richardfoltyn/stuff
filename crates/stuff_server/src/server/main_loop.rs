use anyhow::{Result, ensure};
use crossbeam_channel::{select_biased, unbounded};
use lsp_server::{Message, Request};
use lsp_types::{
    DocumentFormattingRequest, ExitNotification, Notification as _, RegistrationRequest,
    Request as _,
};
use serde_json::json;

use super::{Server, api};

impl Server {
    pub(super) fn main_loop(&mut self) -> Result<()> {
        if self.dynamic_formatting {
            let registration = Request::new(
                0.into(),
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
            );
            self.connection.sender.send(registration.into())?;
        }
        std::thread::scope(|scope| {
            let (jobs, worker) = unbounded();
            let (results, completed) = unbounded();
            std::thread::Builder::new()
                .name("stuff:format".to_owned())
                .spawn_scoped(scope, move || api::format_worker(&worker, &results))?;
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
                        Message::Response(response) => {
                            if let Err(error) = response.response_result {
                                eprintln!("Registration failed: {}", error.message);
                            }
                        }
                    },
                    recv(completed) -> result => {
                        let (snapshot, response) = result?;
                        if let Some(response) = self.session.complete(&snapshot, response) {
                            self.connection.sender.send(response.into())?;
                        }
                    }
                }
            }
        })
    }
}
