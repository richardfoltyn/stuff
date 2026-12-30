mod capabilities;
mod code_action;
mod formatting;
mod workspace;

use std::thread::JoinHandle;
use std::time::Duration;

use lsp_server::{Connection, Message, Notification, Request, Response};
use lsp_types::Uri;
use serde_json::{Value, json};
use stuff_server::{ConnectionInitializer, Server, WorkspaceTrust};

struct TestServer {
    thread: Option<JoinHandle<anyhow::Result<()>>>,
    client: Connection,
    initialization_result: Value,
    next_id: i32,
}

impl TestServer {
    fn new(capabilities: Value, trust: WorkspaceTrust) -> Self {
        let (connection, client) = ConnectionInitializer::memory();
        let thread = std::thread::spawn(move || Server::new(connection, trust)?.run());
        let mut server = Self {
            thread: Some(thread),
            client,
            initialization_result: Value::Null,
            next_id: 0,
        };
        let mut params = json!({"processId": null, "rootUri": null});
        params["capabilities"] = capabilities;
        server.initialization_result = server
            .request("initialize", params)
            .response_result
            .unwrap();
        server.notify("initialized", json!({}));
        server
    }

    fn receive(&self) -> Message {
        self.client
            .receiver
            .recv_timeout(Duration::from_secs(10))
            .unwrap()
    }

    fn request(&mut self, method: &str, params: Value) -> Response {
        self.next_id += 1;
        let request = Request::new(self.next_id.into(), method.to_owned(), params);
        self.client.sender.send(request.into()).unwrap();
        let Message::Response(response) = self.receive() else {
            panic!("Expected a response to {method}")
        };
        assert_eq!(response.id, self.next_id.into());
        response
    }

    fn notify(&self, method: &str, params: Value) {
        let notification = Notification::new(method.to_owned(), params);
        self.client.sender.send(notification.into()).unwrap();
    }

    fn open(&self, uri: &Uri, text: &str) {
        self.notify(
            "textDocument/didOpen",
            json!({
                "textDocument":{"uri":uri,"languageId":"stata","version":1,"text":text}
            }),
        );
    }

    fn change(&self, uri: &Uri, version: i32, changes: Value) {
        let mut params = json!({"textDocument": {"uri": uri, "version": version}});
        params["contentChanges"] = changes;
        self.notify("textDocument/didChange", params);
    }

    fn format(&mut self, uri: &Uri) -> Response {
        self.request(
            "textDocument/formatting",
            json!({
                "textDocument":{"uri":uri}, "options":{"tabSize":8,"insertSpaces":false}
            }),
        )
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert_eq!(
                self.request("shutdown", Value::Null)
                    .response_result
                    .unwrap(),
                Value::Null
            );
            self.notify("exit", Value::Null);
            self.thread.take().unwrap().join().unwrap().unwrap();
            assert!(self.client.receiver.is_empty());
        }
    }
}
