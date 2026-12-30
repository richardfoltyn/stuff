use crate::{TestServer, WorkspaceTrust};
use lsp_types::Uri;
use serde_json::{Value, json};

#[test]
fn unsaved_changes_and_reopening() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("my démo.do");
    let uri = Uri::from_file_path(&path).unwrap();
    let mut server = TestServer::new(json!({}), WorkspaceTrust::Untrusted);
    server.open(&uri, "if 1 {\r\ndisplay \"🐦\"\r\n}\r\n");
    server.change(&uri, 2, json!([
        {"range":{"start":{"line":1,"character":11},"end":{"line":1,"character":11}},"text":"!"},
        {"range":{"start":{"line":1,"character":12},"end":{"line":1,"character":12}},"text":"?"}
    ]));
    // Out-of-order notifications must not replace the live version.
    server.change(&uri, 1, json!([{"text":"stale"}]));
    let edits = server.format(&uri).response_result.unwrap();
    assert_eq!(
        edits,
        json!([{
            "range":{"start":{"line":1,"character":0},"end":{"line":2,"character":0}},
            "newText":"    display \"🐦!?\"\r\n"
        }])
    );
    server.change(
        &uri,
        3,
        json!([{"text":"if 1 {\r\n    display \"🐦!?\"\r\n}\r\n"}]),
    );
    assert_eq!(server.format(&uri).response_result.unwrap(), Value::Null);
    server.notify("textDocument/didClose", json!({"textDocument":{"uri":uri}}));
    assert_eq!(server.format(&uri).response_result.unwrap(), Value::Null);
    server.open(&uri, "gen x=1\n");
    assert_eq!(
        server.format(&uri).response_result.unwrap()[0]["newText"],
        "gen x = 1\n"
    );
    assert!(!path.exists());
}

#[test]
fn incremental_edit_through_unterminated_eof_keeps_formatting_in_sync() {
    let temp = tempfile::tempdir().unwrap();
    let uri = Uri::from_file_path(temp.path().join("no_eol.do")).unwrap();
    let mut server = TestServer::new(json!({}), WorkspaceTrust::Untrusted);
    server.open(&uri, "gen x=1\ngen y=2");
    server.change(
        &uri,
        2,
        json!([{
            "range":{"start":{"line":1,"character":7},"end":{"line":2,"character":0}},
            "text":"\ngen z=3\n"
        }]),
    );
    server.change(
        &uri,
        3,
        json!([{
            "range":{"start":{"line":2,"character":6},"end":{"line":2,"character":7}},
            "text":"4"
        }]),
    );
    assert_eq!(
        server.format(&uri).response_result.unwrap(),
        json!([{
            "range":{"start":{"line":0,"character":0},"end":{"line":3,"character":0}},
            "newText":"gen x = 1\ngen y = 2\ngen z = 4\n"
        }])
    );
}

#[test]
fn invalid_source_and_bad_edits_do_not_kill_session() {
    let temp = tempfile::tempdir().unwrap();
    let uri = Uri::from_file_path(temp.path().join("broken.do")).unwrap();
    let mut server = TestServer::new(json!({}), WorkspaceTrust::Trusted);
    server.open(&uri, "if 1 {\ndisplay 1\n");
    assert_eq!(server.format(&uri).response_result.unwrap(), Value::Null);
    server.change(&uri, 2, json!([{"text":"if 1 {\ndisplay 1\n}\n"}]));
    assert!(server.format(&uri).response_result.unwrap().is_array());
    server.change(
        &uri,
        3,
        json!([{
            "range":{"start":{"line":1,"character":1},"end":{"line":0,"character":0}},"text":""
        }]),
    );
    assert_eq!(server.format(&uri).response_result.unwrap(), Value::Null);
    server.change(&uri, 4, json!([{"text":"gen x=1\n"}]));
    assert!(server.format(&uri).response_result.unwrap().is_array());
}

#[test]
fn null_range_replaces_the_document_and_restores_sync() {
    let temp = tempfile::tempdir().unwrap();
    let uri = Uri::from_file_path(temp.path().join("replace.do")).unwrap();
    for mut changes in [
        json!([{"range":null,"text":"gen y=2\n"}]),
        json!([{"range":null,"rangeLength":null,"text":"gen y=2\n"}]),
    ] {
        let mut server = TestServer::new(json!({}), WorkspaceTrust::Untrusted);
        server.open(&uri, "gen x=1\n");
        server.change(&uri, 2, changes.clone());
        assert_eq!(
            server.format(&uri).response_result.unwrap()[0]["newText"],
            "gen y = 2\n"
        );

        server.change(&uri, 3, json!([{"range":{"start":-1},"text":"gen z=3\n"}]));
        assert_eq!(server.format(&uri).response_result.unwrap(), Value::Null);
        changes[0]["text"] = json!("gen recovered=4\n");
        server.change(&uri, 4, changes);
        assert_eq!(
            server.format(&uri).response_result.unwrap()[0]["newText"],
            "gen recovered = 4\n"
        );
    }
}

#[test]
fn malformed_non_null_ranges_invalidate_the_document() {
    let temp = tempfile::tempdir().unwrap();
    let uri = Uri::from_file_path(temp.path().join("broken.do")).unwrap();
    for range in [
        json!({"start":-1}),
        json!({}),
        json!([]),
        json!(123),
        json!(false),
        json!(""),
    ] {
        let mut server = TestServer::new(json!({}), WorkspaceTrust::Untrusted);
        server.open(&uri, "gen x=1\n");
        server.change(&uri, 2, json!([{"range":range,"text":"gen y=2\n"}]));
        assert_eq!(
            server.format(&uri).response_result.unwrap(),
            Value::Null,
            "{range}"
        );
    }
}

#[test]
fn delayed_replacement_cannot_recover_a_newer_failed_change() {
    let temp = tempfile::tempdir().unwrap();
    let uri = Uri::from_file_path(temp.path().join("late.do")).unwrap();
    let mut server = TestServer::new(json!({}), WorkspaceTrust::Trusted);
    server.open(&uri, "gen original=1\n");
    for (version, range) in [
        (
            5,
            json!({"start":{"line":0,"character":4},"end":{"line":0,"character":0}}),
        ),
        (9, json!({"start":-1})),
    ] {
        server.change(&uri, version, json!([{"range":range,"text":"x"}]));
        server.change(&uri, version - 1, json!([{"text":"gen stale=1\n"}]));
        assert_eq!(server.format(&uri).response_result.unwrap(), Value::Null);

        server.change(&uri, version + 1, json!([{"text":"gen fresh=1\n"}]));
        assert_eq!(
            server.format(&uri).response_result.unwrap()[0]["newText"],
            "gen fresh = 1\n"
        );
    }
}

#[test]
fn unsupported_documents() {
    let temp = tempfile::tempdir().unwrap();
    let mut server = TestServer::new(json!({}), WorkspaceTrust::Trusted);
    for (uri, language) in [
        (
            Uri::from_file_path(temp.path().join("a.mata")).unwrap(),
            "stata",
        ),
        (
            Uri::from_file_path(temp.path().join("a.do")).unwrap(),
            "plaintext",
        ),
        (Uri::parse("untitled:demo.do").unwrap(), "stata"),
        (Uri::parse("file://remote/source.do").unwrap(), "stata"),
    ] {
        server.notify(
            "textDocument/didOpen",
            json!({
                "textDocument":{"uri":uri,"languageId":language,"version":1,"text":"gen x=1\n"}
            }),
        );
        assert_eq!(server.format(&uri).response_result.unwrap(), Value::Null);
    }
}
