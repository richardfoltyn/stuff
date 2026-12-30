use crate::{TestServer, WorkspaceTrust};
use lsp_server::{ErrorCode, Response};
use lsp_types::Uri;
use serde_json::{Value, json};
use std::fs;

impl TestServer {
    fn code_actions(&mut self, uri: &Uri) -> Response {
        self.request(
            "textDocument/codeAction",
            json!({
                "textDocument":{"uri":uri},
                "range":{"start":{"line":0,"character":0},"end":{"line":0,"character":0}},
                "context":{"diagnostics":[]}
            }),
        )
    }

    fn resolve(&mut self, action: &Value) -> Value {
        self.request("codeAction/resolve", action.clone())
            .response_result
            .unwrap()
    }
}

#[test]
fn deferred_actions_cannot_edit_a_changed_or_reopened_document() {
    let temp = tempfile::tempdir().unwrap();
    let uri = Uri::from_file_path(temp.path().join("test.do")).unwrap();
    let capabilities = json!({
        "textDocument":{"codeAction":{"dataSupport":true,"resolveSupport":{"properties":["edit"]}}}
    });
    let mut server = TestServer::new(capabilities, WorkspaceTrust::Trusted);
    server.open(&uri, "gen x=1\n");
    let action = server.code_actions(&uri).response_result.unwrap()[0].take();
    let resolved = server.resolve(&action);
    assert_eq!(
        resolved["edit"]["changes"][uri.as_str()][0]["newText"],
        "generate x=1\n"
    );

    server.change(&uri, 2, json!([{"text":"gen x=2\n"}]));
    assert_eq!(server.resolve(&action), action);
    server.notify("textDocument/didClose", json!({"textDocument":{"uri":uri}}));
    assert_eq!(server.resolve(&resolved), action);
    assert!(server.code_actions(&uri).response_result.unwrap().is_null());

    // Same URI and client version, but the original action is no longer valid.
    server.open(&uri, "gen y=1\n");
    assert_eq!(server.resolve(&resolved), action);
    let current = server.code_actions(&uri).response_result.unwrap()[0].take();
    assert_eq!(
        server.resolve(&current)["edit"]["changes"][uri.as_str()][0]["newText"],
        "generate y=1\n"
    );
}

#[test]
fn deferral_requires_data_and_edit_resolution_support() {
    let temp = tempfile::tempdir().unwrap();
    let uri = Uri::from_file_path(temp.path().join("x.ado")).unwrap();
    for action in [
        json!({}),
        json!({"resolveSupport":{"properties":["edit"]}}),
        json!({"dataSupport":true,"resolveSupport":{"properties":["command"]}}),
    ] {
        let mut server = TestServer::new(
            json!({"textDocument":{"codeAction":action}}),
            WorkspaceTrust::Trusted,
        );
        server.open(&uri, "gen x=1\n");
        let actions = server.code_actions(&uri).response_result.unwrap();
        assert_eq!(
            actions[0]["edit"]["changes"][uri.as_str()][0]["newText"],
            "generate x=1\n"
        );
    }
}

#[test]
fn invalid_input_and_project_settings_are_recoverable() {
    let temp = tempfile::tempdir().unwrap();
    let config = temp.path().join("stuff.toml");
    let uri = Uri::from_file_path(temp.path().join("rules.ado")).unwrap();
    let mut server = TestServer::new(json!({}), WorkspaceTrust::Untrusted);
    let mata = Uri::from_file_path(temp.path().join("rules.mata")).unwrap();
    server.open(&mata, "gen x=1\n");
    assert!(
        server
            .code_actions(&mata)
            .response_result
            .unwrap()
            .is_null()
    );
    server.open(&uri, "* note\nif 1 {\ngen x=1\n");
    assert_eq!(
        server.code_actions(&uri).response_result.unwrap(),
        json!([])
    );
    server.change(&uri, 2, json!([{"text":"* note\nsu x, d\n"}]));
    fs::write(&config, "invalid = [").unwrap();
    assert_eq!(
        server.code_actions(&uri).response_result.unwrap_err().code,
        ErrorCode::RequestFailed as i32
    );
    fs::write(
        &config,
        "[lint]\nunfixable=['ABR002']\nper-file-ignores={'*.ado'=['C001']}",
    )
    .unwrap();
    let actions = server.code_actions(&uri).response_result.unwrap();
    assert_eq!(
        actions[0]["edit"]["changes"][uri.as_str()],
        json!([{
            "range":{"start":{"line":1,"character":0},"end":{"line":2,"character":0}},
            "newText":"summarize x, d\n"
        }])
    );
}

#[test]
#[cfg(unix)]
fn fix_all_honors_symlink_target_restrictions() {
    let temp = tempfile::tempdir().unwrap();
    let target = temp.path().join("target");
    fs::create_dir(&target).unwrap();
    fs::write(target.join("file.do"), "display 0\n").unwrap();
    fs::write(target.join("stuff.toml"), "[lint]\nunfixable=['ABR001']").unwrap();
    let link = temp.path().join("link.do");
    std::os::unix::fs::symlink("target/file.do", &link).unwrap();
    let uri = Uri::from_file_path(link).unwrap();
    let mut server = TestServer::new(json!({}), WorkspaceTrust::Trusted);
    server.open(&uri, "gen x=1\n");
    assert_eq!(
        server.code_actions(&uri).response_result.unwrap(),
        json!([])
    );
    fs::write(target.join("stuff.toml"), "").unwrap();
    assert!(server.code_actions(&uri).response_result.unwrap()[0]["edit"].is_object());
}
