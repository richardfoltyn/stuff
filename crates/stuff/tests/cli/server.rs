use super::{CliTest, command, corpus};
use lsp_server::{ErrorCode, Message, Notification, Request, Response, ResponseError};
use lsp_types::{Position, TextEdit, Uri};
use ruff_source_file::LineIndex;
use serde_json::{Value, json};
use std::fs;
use std::io::BufReader;
use std::process::{ChildStdin, ChildStdout, Stdio};
use std::thread;
use std::time::{Duration, Instant};

struct Client {
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    id: i32,
}

impl Client {
    fn notify(&mut self, method: &str, params: Value) {
        Message::from(Notification::new(method.into(), params))
            .write(&mut self.stdin)
            .unwrap();
    }

    fn request(&mut self, method: &str, params: Value) {
        self.id += 1;
        Message::from(Request::new(self.id.into(), method.into(), params))
            .write(&mut self.stdin)
            .unwrap();
    }

    fn response(&mut self) -> Result<Value, ResponseError> {
        let message = Message::read(&mut self.stdout).unwrap().unwrap();
        let Message::Response(response) = message else {
            panic!("Unexpected server message: {message:?}");
        };
        assert_eq!(response.id, self.id.into());
        response.response_result
    }

    fn open(&mut self, uri: &Uri, text: &str) {
        self.notify(
            "textDocument/didOpen",
            json!({"textDocument": {"uri": uri, "languageId": "stata", "version": 1, "text": text}}),
        );
    }

    fn format_request(&mut self, uri: &Uri) {
        self.request(
            "textDocument/formatting",
            json!({"textDocument": {"uri": uri}, "options": {"tabSize": 8, "insertSpaces": true}}),
        );
    }

    fn assert_no_edits(&mut self, uri: &Uri) {
        self.format_request(uri);
        assert_eq!(self.response().unwrap(), Value::Null);
    }

    fn code_actions(&mut self, uri: &Uri, only: &[&str]) -> Value {
        self.request(
            "textDocument/codeAction",
            json!({
                "textDocument": {"uri": uri},
                "range": {"start":{"line":0,"character":0},"end":{"line":0,"character":0}},
                "context": {"diagnostics": [],"only":only}
            }),
        );
        self.response().unwrap()
    }

    fn autofix(&mut self, uri: &Uri, version: i32) {
        self.request(
            "workspace/executeCommand",
            json!({
                "command":"stuff.applyAutofix",
                "arguments":[{"uri":uri,"version":version}]
            }),
        );
    }

    fn assert_matches_cli(&mut self, test: &CliTest, uri: &Uri, source: &str) {
        let path = uri.to_file_path().unwrap();
        let expected = test.run(
            &["format", "--stdin-filename", path.to_str().unwrap(), "-"],
            source.as_bytes(),
            0,
        );
        self.format_request(uri);
        let [edit]: [TextEdit; 1] = serde_json::from_value(self.response().unwrap()).unwrap();
        let output = apply_edit(source, &edit);
        assert_eq!(output, String::from_utf8(expected.stdout).unwrap(), "{uri}");
        self.notify(
            "textDocument/didChange",
            json!({"textDocument": {"uri": uri, "version": 3}, "contentChanges": [{"text": output}]}),
        );
        self.assert_no_edits(uri);
    }
}

// These buffers all end in a newline. Both boundaries must be line starts.
fn apply_edit(source: &str, edit: &TextEdit) -> String {
    let index = LineIndex::from_source_text(source);
    let offset = |position: Position| {
        assert_eq!(position.character, 0);
        index.line_starts()[position.line as usize].to_usize()
    };
    let mut output = source.to_owned();
    output.replace_range(
        offset(edit.range.start)..offset(edit.range.end),
        &edit.new_text,
    );
    output
}

// Keep the deadline outside the protocol thread so it also covers blocked pipe I/O.
fn with_server(test: &CliTest, capabilities: Value, interact: impl FnOnce(&mut Client) + Send) {
    let stderr = test.0.join("stderr");
    let mut child = command()
        .current_dir(&test.0)
        .args(["server", "--untrusted-workspace"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(fs::File::create(&stderr).unwrap())
        .spawn()
        .unwrap();
    let mut client = Client {
        stdin: child.stdin.take().unwrap(),
        stdout: BufReader::new(child.stdout.take().unwrap()),
        id: 0,
    };
    thread::scope(|scope| {
        scope.spawn(move || {
            client.request("initialize", json!({"capabilities": capabilities}));
            let init = client.response().unwrap();
            assert_eq!(init["serverInfo"]["name"], "stuff");
            assert_eq!(init["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
            assert_eq!(init["capabilities"]["documentFormattingProvider"], true);
            assert_eq!(
                init["capabilities"]["codeActionProvider"]["codeActionKinds"],
                json!(["source.fixAll.stuff"])
            );
            assert_eq!(
                init["capabilities"]["executeCommandProvider"]["commands"],
                json!(["stuff.applyAutofix"])
            );
            client.notify("initialized", json!({}));
            interact(&mut client);
            client.request("shutdown", Value::Null);
            assert_eq!(client.response().unwrap(), Value::Null);
            client.notify("exit", Value::Null);
            assert!(Message::read(&mut client.stdout).unwrap().is_none());
        });
        let start = Instant::now();
        while child.try_wait().unwrap().is_none() {
            if start.elapsed() > Duration::from_secs(30) {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("Timed out waiting for stuff server");
            }
            thread::sleep(Duration::from_millis(10));
        }
    });
    let status = child.wait().unwrap();
    assert!(
        status.success(),
        "{status}: {}",
        fs::read_to_string(stderr).unwrap()
    );
}

#[test]
fn server_help() {
    let test = CliTest::new();
    for (args, expected) in [
        (&["--help"][..], "server"),
        (&["server", "--help"], "--untrusted-workspace"),
    ] {
        let output = test.run(args, b"", 0);
        assert!(String::from_utf8(output.stdout).unwrap().contains(expected));
        assert_eq!(output.stderr, b"");
    }
}

#[test]
fn format_unsaved_documents() {
    let test = CliTest::new();
    let name = "nested/étude 1.do";
    let path = test.0.join(name);
    let uri = Uri::from_file_path(&path).unwrap();
    let skip = Uri::from_file_path(test.0.join("nested/skip.ado")).unwrap();
    let invalid = "if 1 {\r\ndisplay \"🌍\"";
    let source = format!("{invalid}\r\n}}\r\n");
    test.write(name, "display 0\n");
    test.write("stuff.toml", "indent-width=4\n");
    test.write(
        "nested/stuff.toml",
        "indent-width=2\nforce-exclude=true\n[format]\nexclude=['skip.ado','generated']\n",
    );
    with_server(&test, json!({}), |client| {
        client.open(&uri, invalid);
        client.assert_no_edits(&uri);
        client.open(&skip, &source);
        client.assert_no_edits(&skip);
        let generated = Uri::from_file_path(test.0.join("nested/generated/x.do")).unwrap();
        client.open(&generated, &source);
        client.assert_no_edits(&generated);
        // The insertion point after the closing quote counts the emoji as two UTF-16 units.
        let end = json!({"line": 1, "character": 12});
        client.notify(
            "textDocument/didChange",
            json!({
                "textDocument": {"uri": uri, "version": 2},
                "contentChanges": [{"range": {"start": end, "end": end}, "text": "\r\n}\r\n"}]
            }),
        );
        client.assert_matches_cli(&test, &uri, &source);
        client.notify(
            "textDocument/didClose",
            json!({"textDocument": {"uri": uri}}),
        );
        client.assert_no_edits(&uri);
        client.open(&uri, &source);
        test.write("nested/stuff.toml", "indent-width=0\n");
        client.format_request(&uri);
        assert_eq!(
            client.response().unwrap_err().code,
            ErrorCode::RequestFailed as i32
        );
        test.write("nested/stuff.toml", "indent-width=3\n");
        client.assert_matches_cli(&test, &uri, &source);
    });
    assert_eq!(fs::read(path).unwrap(), b"display 0\n");
    assert!(
        fs::read_to_string(test.0.join("stderr"))
            .unwrap()
            .contains("étude 1.do")
    );
}

#[test]
#[cfg(unix)]
fn symlinks_resolve_settings_independently_of_server_directory() {
    use std::os::unix::fs::symlink;

    let server = CliTest::new();
    let docs = CliTest::new();
    let source = "if 1 {\ndisplay 1\n}\n";
    docs.write("real/test.do", source);
    fs::create_dir(docs.0.join("project")).unwrap();
    symlink("../real/test.do", docs.0.join("project/link.do")).unwrap();
    symlink("real", docs.0.join("linked")).unwrap();
    let uri = |name| Uri::from_file_path(docs.0.join(name)).unwrap();
    let link = uri("project/link.do");
    let linked = uri("linked/test.do");
    let unsaved = uri("project/new.ado");
    with_server(&server, json!({}), |client| {
        let assert_indent = |client: &mut Client, uri: &Uri, indent: &str| {
            client.format_request(uri);
            let [edit]: [TextEdit; 1] = serde_json::from_value(client.response().unwrap()).unwrap();
            assert_eq!(edit.new_text, format!("{indent}display 1\n"), "{uri}");
        };
        client.open(&link, source);
        client.open(&linked, source);
        for config in ["indent-width=2", "exclude=['*.do']", "invalid = ["] {
            server.write("stuff.toml", config);
            assert_indent(client, &link, "    ");
            assert_indent(client, &linked, "    ");
        }

        // The link's configuration applies to its name alone. An exclusion
        // matching the target only counts in the target's own project.
        docs.write(
            "project/stuff.toml",
            "indent-width=3\nexclude=['test.do']\n",
        );
        assert_indent(client, &link, "   ");
        client.open(&unsaved, source);
        assert_indent(client, &unsaved, "   ");
        docs.write("real/stuff.toml", "exclude=['test.do']\n");
        client.assert_no_edits(&link);
        client.assert_no_edits(&linked);
    });
}

#[test]
fn format_ssc_buffers() {
    let test = CliTest::new();
    with_server(&test, json!({}), |client| {
        for name in [
            "apc/apc_example.do",
            "reghdfe/reghdfe.ado",
            "estout/esttab.ado",
        ] {
            let source = fs::read_to_string(corpus::root().join(name)).unwrap();
            let path = test.0.join(name);
            let uri = Uri::from_file_path(&path).unwrap();
            client.open(&uri, &source);

            // A completed request can race cancellation. Either way, it must receive
            // exactly one reply and the next request must see the original buffer.
            client.format_request(&uri);
            client.notify("$/cancelRequest", json!({"id": client.id}));
            if let Err(error) = client.response() {
                assert_eq!(error.code, ErrorCode::RequestCanceled as i32);
            }
            client.assert_matches_cli(&test, &uri, &source);
            assert!(!path.exists());
        }
    });
}

#[test]
fn fix_all_unsaved_document_matches_check_stdin() {
    let test = CliTest::new();
    let name = "nested/étude 1.do";
    let path = test.0.join(name);
    let uri = Uri::from_file_path(&path).unwrap();
    let skip = Uri::from_file_path(test.0.join("nested/skip.ado")).unwrap();
    let source = "display \"🌍\"\r\ngen x=1\r\nqui sum x, d\r\nsu x // noqa: ABR001\r\n";
    test.write(name, "display 0\n");
    test.write("stuff.toml", "[lint]\nignore=['ABR001']");
    test.write(
        "nested/stuff.toml",
        "force-exclude=true\n[lint]\nexclude=['skip.ado']\n[format]\nexclude=['*.do']",
    );
    let expected = test.run(
        &[
            "check",
            "--fix",
            "--stdin-filename",
            path.to_str().unwrap(),
            "-",
        ],
        source.as_bytes(),
        0,
    );
    assert_eq!(
        String::from_utf8_lossy(&expected.stdout),
        "display \"🌍\"\r\ngenerate x=1\r\nquietly summarize x, detail\r\nsu x // noqa: ABR001\r\n"
    );

    // Data support alone cannot defer the edit.
    let capabilities = json!({"textDocument":{"codeAction":{"dataSupport":true}}});
    with_server(&test, capabilities, |client| {
        client.open(&uri, "display 0\r\n");
        client.notify(
            "textDocument/didChange",
            json!({
                "textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":source}]
            }),
        );
        client.assert_no_edits(&uri);
        client.open(&skip, "gen x=1\n");
        assert_eq!(client.code_actions(&skip, &["source"]), json!([]));
        client.format_request(&skip);
        assert!(client.response().unwrap().is_array());

        for kind in [
            "quickfix",
            "source.fixAll.other",
            "source.fix",
            "source.fixAll.stuff.extra",
        ] {
            assert_eq!(client.code_actions(&uri, &[kind]), json!([]));
        }
        let actions = client.code_actions(&uri, &["source.fixAll.stuff"]);
        assert_eq!(actions, client.code_actions(&uri, &["source"]));
        assert_eq!(
            actions,
            client.code_actions(&uri, &["quickfix", "source.fixAll"])
        );
        let [action]: [Value; 1] = serde_json::from_value(actions).unwrap();
        assert_eq!(action["kind"], "source.fixAll.stuff");
        assert!(action["data"].is_null());
        let [edit]: [TextEdit; 1] =
            serde_json::from_value(action["edit"]["changes"][uri.as_str()].clone()).unwrap();
        assert_eq!(edit.range.start.line, 1);
        assert_eq!(edit.range.end.line, 3);
        let output = apply_edit(source, &edit);
        assert_eq!(output.as_bytes(), expected.stdout);
        client.notify(
            "textDocument/didChange",
            json!({
                "textDocument":{"uri":uri,"version":3},"contentChanges":[{"text":output}]
            }),
        );
        assert_eq!(client.code_actions(&uri, &["source.fixAll"]), json!([]));
        client.autofix(&uri, 3);
        assert_eq!(
            client.response().unwrap_err().code,
            ErrorCode::RequestFailed as i32
        );
    });
    assert_eq!(fs::read(path).unwrap(), b"display 0\n");
}

#[test]
fn deferred_and_command_fixes_share_the_versioned_edit() {
    let test = CliTest::new();
    let path = test.0.join("unsaved.ado");
    let uri = Uri::from_file_path(&path).unwrap();
    let source = "qui reg y x [pw=w], nocons l(90)\ndisplay e(cmdline)\n";
    let capabilities = json!({
        "workspace":{"applyEdit":true,"workspaceEdit":{"documentChanges":true}},
        "textDocument":{"codeAction":{"dataSupport":true,"resolveSupport":{"properties":["edit"]}}}
    });
    with_server(&test, capabilities, |client| {
        client.open(&uri, source);
        let action = client.code_actions(&uri, &["source.fixAll.stuff"])[0].take();
        assert!(action["edit"].is_null());
        assert_eq!(action["data"]["uri"], uri.as_str());
        client.request("codeAction/resolve", action.clone());
        assert!(client.response().unwrap().get("edit").is_none());

        // The fixer must read the configuration at resolution time.
        test.write("stuff.toml", "unsafe-fixes = true\n");
        client.request("codeAction/resolve", action);
        let resolved = client.response().unwrap();
        let change = &resolved["edit"]["documentChanges"][0];
        assert_eq!(change["textDocument"], json!({"uri":uri,"version":1}));
        let [edit]: [TextEdit; 1] = serde_json::from_value(change["edits"].clone()).unwrap();
        let expected = test.run(
            &[
                "check",
                "--fix",
                "--stdin-filename",
                path.to_str().unwrap(),
                "-",
            ],
            source.as_bytes(),
            0,
        );
        let output = apply_edit(source, &edit);
        assert_eq!(output.as_bytes(), expected.stdout);

        // A stale command must not send workspace/applyEdit.
        client.autofix(&uri, 0);
        assert_eq!(client.response().unwrap(), Value::Null);
        for applied in [false, true] {
            client.autofix(&uri, 1);
            let Message::Request(request) = Message::read(&mut client.stdout).unwrap().unwrap()
            else {
                panic!("Expected an apply edit request");
            };
            assert_eq!(request.method, "workspace/applyEdit");
            assert_eq!(request.params["edit"], resolved["edit"]);
            let result = if applied {
                json!({"applied":true})
            } else {
                json!({"applied":false,"failureReason":"document is read-only"})
            };
            Message::from(Response::new_ok(request.id, result))
                .write(&mut client.stdin)
                .unwrap();
            assert_eq!(client.response().unwrap(), Value::Null);
        }
        client.notify(
            "textDocument/didChange",
            json!({
                "textDocument":{"uri":uri,"version":2},"contentChanges":[{"text":output}]
            }),
        );
        client.autofix(&uri, 2);
        assert_eq!(client.response().unwrap(), Value::Null);
    });
    assert!(!path.exists());
    assert!(
        fs::read_to_string(test.0.join("stderr"))
            .unwrap()
            .contains("document is read-only")
    );
}
