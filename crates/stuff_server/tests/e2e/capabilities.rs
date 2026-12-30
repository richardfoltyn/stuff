use crate::{TestServer, WorkspaceTrust};
use lsp_server::{ErrorCode, Message, Response};
use serde_json::{Value, json};

#[test]
fn static_registration_and_unknown_requests() {
    let mut server = TestServer::new(json!({}), WorkspaceTrust::Trusted);
    let init = &server.initialization_result;
    assert_eq!(init["serverInfo"]["name"], "stuff");
    assert_eq!(init["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        init["capabilities"],
        json!({
            "positionEncoding":"utf-16",
            "documentFormattingProvider":true,
            "codeActionProvider":{"codeActionKinds":["source.fixAll.stuff"],"resolveProvider":true},
            "executeCommandProvider":{"commands":["stuff.applyAutofix"]},
            "textDocumentSync":{"openClose":true,"change":2}
        })
    );
    for (method, code) in [
        ("textDocument/definition", ErrorCode::MethodNotFound),
        ("textDocument/formatting", ErrorCode::InvalidParams),
        ("textDocument/codeAction", ErrorCode::InvalidParams),
        ("codeAction/resolve", ErrorCode::InvalidParams),
        ("workspace/executeCommand", ErrorCode::InvalidParams),
    ] {
        let error = server
            .request(method, json!({}))
            .response_result
            .unwrap_err();
        assert_eq!(error.code, code as i32);
    }
}

#[test]
fn dynamically_registers_only_stata_formatting() {
    let server = TestServer::new(
        json!({
            "textDocument":{"formatting":{"dynamicRegistration":true}},
            "general":{"positionEncodings":["utf-16", "utf-8"]}
        }),
        WorkspaceTrust::Trusted,
    );
    let capabilities = &server.initialization_result["capabilities"];
    assert_eq!(capabilities["positionEncoding"], "utf-8");
    assert!(capabilities.get("documentFormattingProvider").is_none());
    let Message::Request(request) = server.receive() else {
        panic!("Expected a registration")
    };
    assert_eq!(request.method, "client/registerCapability");
    assert_eq!(
        request.params["registrations"],
        json!([{
            "id":"stuff-server-format", "method":"textDocument/formatting",
            "registerOptions":{"documentSelector":[{"language":"stata","scheme":"file","pattern":"**/*.{do,ado}"}]}
        }])
    );
    server
        .client
        .sender
        .send(Response::new_ok(request.id, Value::Null).into())
        .unwrap();
}
