use super::CliTest;
use std::fs;

const INPUT: &[u8] = b"if 1 {\nsu x [aw=w]\n}\n";
const OUTPUT: &[u8] = b"if 1 {\n    su x [aw=w]\n}\n";

#[test]
fn io_errors_preserve_other_diagnostics() {
    let test = CliTest::new();
    test.write("b.do", "gen x=1\n");
    for (command, status, error, finding) in [
        (&["check"][..], 1, "E902", "ABR001"),
        (&["format", "--check"][..], 2, "io", "unformatted"),
    ] {
        let run = |format| {
            let mut args = command.to_vec();
            args.extend([format, "c.do", "b.do", "a.do", "./a.do"]);
            let output = test.run(&args, b"", status);
            assert!(output.stderr.is_empty(), "{output:?}");
            output.stdout
        };
        let rows: Vec<serde_json::Value> =
            serde_json::from_slice(&run("--output-format=json")).unwrap();
        let lines: Vec<serde_json::Value> = String::from_utf8(run("--output-format=json-lines"))
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(rows, lines);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1]["code"], finding);
        assert_eq!(rows[1]["fix"]["applicability"], "safe");
        for (row, name) in [(&rows[0], "a.do"), (&rows[2], "c.do")] {
            assert!(row["filename"].as_str().unwrap().ends_with(name));
            assert_eq!(row["code"], error);
            assert!(row["fix"].is_null() && row["noqa_row"].is_null());
            assert_eq!(row["location"], row["end_location"]);
            if error == "E902" {
                assert_eq!(row["name"], "io-error");
                assert_eq!(row["location"], serde_json::json!({"row": 1, "column": 1}));
            } else {
                assert!(row["location"].is_null());
            }
        }
        let concise = String::from_utf8(run("--output-format=concise")).unwrap();
        assert!(concise.contains(error) && concise.contains(finding));
    }

    let report = test.run(
        &[
            "check",
            "--statistics",
            "--output-format=json",
            "a.do",
            "c.do",
        ],
        b"",
        1,
    );
    let stats: serde_json::Value = serde_json::from_slice(&report.stdout).unwrap();
    assert_eq!(stats[0]["code"], "E902");
    assert_eq!(stats[0]["count"], 2);
    assert_eq!(stats[0]["fixable"], false);
    assert_eq!(fs::read(test.0.join("b.do")).unwrap(), b"gen x=1\n");
}

#[cfg(unix)]
#[test]
fn unreadable_file_preserves_other_findings() {
    use std::os::unix::fs::PermissionsExt;

    let test = CliTest::new();
    test.write("a.do", "display 1\n");
    let path = test.0.join("a.do");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    // Privileged processes may still read a file with mode 000.
    if fs::File::open(&path).is_ok() {
        return;
    }
    test.write("b.do", "gen x=1\n");
    for (command, status, error, finding) in [
        (&["check"][..], 1, "E902", "ABR001"),
        (&["format", "--check"][..], 2, "io", "unformatted"),
    ] {
        let mut args = command.to_vec();
        args.extend(["--output-format=json", "a.do", "b.do"]);
        let output = test.run(&args, b"", status);
        let rows: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["code"], error);
        assert_eq!(rows[1]["code"], finding);
    }
}

#[test]
fn stdin_modes() {
    let test = CliTest::new();
    let check = test.run(&["format", "--check", "-"], INPUT, 1);
    assert!(check.stdout.is_empty() && check.stderr.is_empty());
    let diff = test.run(
        &["format", "--diff", "--stdin-filename", "demo.do", "-"],
        INPUT,
        1,
    );
    assert_eq!(diff.stdout,b"--- demo.do\n+++ demo.do\n@@ -1,3 +1,3 @@\n if 1 {\n-su x [aw=w]\n+    su x [aw=w]\n }\n\n");
    assert_eq!(diff.stderr, b"");
    assert_eq!(test.run(&["format", "-"], INPUT, 0).stdout, OUTPUT);
    let write = test.run(&["format", "--exit-non-zero-on-format", "-"], INPUT, 0);
    assert_eq!(write.stdout, OUTPUT);
    assert_eq!(test.run(&["format", "-"], OUTPUT, 0).stdout, OUTPUT);
    test.run(&["format", "--check", "-"], OUTPUT, 0);
}

#[test]
fn file_modes_and_failed_validation() {
    let test = CliTest::new();
    let path = test.0.join("test.do");
    test.write("test.do", INPUT);
    let check = test.run(&["format", "--check"], b"", 1);
    assert_eq!(check.stdout,b"unformatted: File would be reformatted\n --> test.do:2:1\n  |\n1 | if 1 {\n  - su x [aw=w]\n2 +     su x [aw=w]\n3 | }\n  |\n\n1 file would be reformatted\n");
    let diff = test.run(&["format", "--diff"], b"", 1);
    assert_eq!(diff.stderr, b"1 file would be reformatted\n");
    assert_eq!(fs::read(&path).unwrap(), INPUT);
    test.run(
        &["format", "--exit-non-zero-on-format", "test.do", "."],
        b"",
        1,
    );
    assert_eq!(fs::read(&path).unwrap(), OUTPUT);
    test.run(&["format", "--exit-non-zero-on-format"], b"", 0);
    for invalid in [b"if 1 {\ndisplay 1\n".as_slice(), b"display \xff"] {
        test.write("test.do", invalid);
        test.run(&["format", "test.do"], b"", 2);
        assert_eq!(fs::read(&path).unwrap(), invalid);
    }
}

#[test]
fn hierarchical_and_fixed_settings() {
    let test = CliTest::new();
    test.write(
        "stuff.toml",
        "indent-width=2\n[format]\nexclude=['skip.do']\n",
    );
    test.write(
        "nested/stuff.toml",
        "extend='../stuff.toml'\n[format]\nindent-style='tab'\n",
    );
    let args = ["format", "--stdin-filename", "nested/new.do"];
    assert_eq!(
        test.run(&args, INPUT, 0).stdout,
        b"if 1 {\n\tsu x [aw=w]\n}\n"
    );
    assert_eq!(
        test.run(
            &[
                "format",
                "--config",
                "stuff.toml",
                "--stdin-filename",
                "nested/new.do"
            ],
            INPUT,
            0
        )
        .stdout,
        b"if 1 {\n  su x [aw=w]\n}\n"
    );
    assert_eq!(
        test.run(
            &[
                "format",
                "--config",
                "indent-width=4",
                "--config",
                "format.indent-style='space'",
                "--stdin-filename",
                "nested/new.do"
            ],
            INPUT,
            0
        )
        .stdout,
        OUTPUT
    );
    assert_eq!(
        test.run(
            &[
                "format",
                "--stdin-filename",
                "nested/skip.do",
                "--force-exclude"
            ],
            INPUT,
            0
        )
        .stdout,
        INPUT
    );
    assert_eq!(
        test.run(&["format", "--isolated", "-"], INPUT, 0).stdout,
        OUTPUT
    );
    test.run(&["format", "--config", "indent-width=0", "-"], INPUT, 2);
    test.run(
        &["format", "--config", "format.unknown=true", "-"],
        INPUT,
        2,
    );
}

#[test]
fn semicolon_noqa_keeps_its_physical_scope() {
    let test = CliTest::new();
    let check = ["check", "--select", "ABR001", "-"];
    let fix = ["check", "--select", "ABR001", "--fix", "-"];
    for (statement, status) in [
        ("reg y x, nocons // noqa: ABR001\n l(90);", 0),
        ("gen x=1; reg y x, nocons // noqa: ABR001\n l(90);", 0),
        ("qui reg price mpg weight // noqa: ABR001\n, level(90);", 0),
        ("reg y x, nocons\n    ; // noqa: ABR001", 1),
    ] {
        let input = format!("#d ;\n{statement}\nlocal z=3;\n#d cr\n");
        test.run(&check, input.as_bytes(), status);
        for width in ["88", "12"] {
            let format = ["format", "--line-length", width, "-"];
            let formatted = test.run(&format, input.as_bytes(), 0).stdout;
            assert!(formatted.ends_with(b"\nlocal z = 3;\n#d cr\n"));
            test.run(&check, &formatted, status);
            test.run(
                &["format", "--check", "--line-length", width, "-"],
                &formatted,
                0,
            );
            let fixed = test.run(&fix, &formatted, 0).stdout;
            assert_eq!(fixed == formatted, status == 0, "{statement}");
            let second = test.run(&format, &fixed, 0).stdout;
            assert_eq!(test.run(&fix, &second, 0).stdout, second);
        }
    }
}

#[test]
fn line_length_and_combined_workflow() {
    let test = CliTest::new();
    test.write("stuff.toml", "line-length=30\nindent-width=2\n");
    let source = b"regress price weight, vce(robust)\r\n";
    assert_eq!(
        test.run(&["format", "--stdin-filename", "sample.do"], source, 0)
            .stdout,
        b"regress price weight, ///\r\n  vce(robust)\r\n"
    );
    assert_eq!(
        test.run(
            &[
                "format",
                "--line-length",
                "60",
                "--stdin-filename",
                "sample.do"
            ],
            source,
            0
        )
        .stdout,
        source
    );
    test.write(
        "test.do",
        "reg price weight [pw = w] ,nocons\nreg price weight, nocons // noqa\n",
    );
    test.run(&["check", "--fix"], b"", 0);
    test.run(&["format"], b"", 0);
    let path = test.0.join("test.do");
    let written = fs::read_to_string(&path).unwrap();
    assert!(written.contains("[pweight=w]"));
    assert!(written.contains("noconstant"));
    assert!(written.ends_with("reg price weight, nocons  // noqa\n"));
    test.run(&["check", "--fix", "--exit-non-zero-on-fix"], b"", 0);
    test.run(&["format", "--exit-non-zero-on-format"], b"", 0);
    assert_eq!(fs::read_to_string(&path).unwrap(), written);
}

#[test]
fn format_check_reports_deletion_only_edits() {
    let test = CliTest::new();
    let source = "    display 1\n";
    test.write("deletion.do", source);
    for output in ["json", "json-lines"] {
        let report = test.run(&["format", "--check", "--output-format", output], b"", 1);
        assert_eq!(report.stderr, b"");
        let value: serde_json::Value = serde_json::from_slice(&report.stdout).unwrap();
        let row = if output == "json" { &value[0] } else { &value };
        assert_eq!(row["code"], "unformatted");
        assert_eq!(
            row["fix"]["edits"],
            serde_json::json!([{
                "location": {"row": 1, "column": 1},
                "end_location": {"row": 1, "column": 5},
                "content": ""
            }])
        );
        assert_eq!(
            fs::read(test.0.join("deletion.do")).unwrap(),
            source.as_bytes()
        );
    }
}

#[test]
fn format_check_without_files() {
    let test = CliTest::new();
    let check = |extra: &[&str]| {
        let run = |options: &[&str]| {
            let mut args = vec!["format", "--check"];
            args.extend_from_slice(extra);
            args.extend_from_slice(options);
            test.run(&args, b"", 0)
        };
        assert_eq!(run(&["--output-format=json"]).stdout, b"[]");
        for format in ["--output-format=json-lines", "--output-format=concise"] {
            assert_eq!(run(&[format]).stdout, b"");
        }
        let silent = run(&["--output-format=json", "--silent"]);
        assert!(silent.stdout.is_empty() && silent.stderr.is_empty());
    };

    check(&[]);
    test.write("skip.do", INPUT);
    check(&["--exclude", "skip.do"]);
    test.write("stuff.toml", "exclude=['skip.do']\n");
    check(&[]);
    test.write("stuff.toml", "[format]\nexclude=['skip.do']\n");
    check(&[]);
}

#[test]
fn format_check_diagnostics() {
    let test = CliTest::new();
    let source = "local π=1\r\n";
    test.write("b.do", source);
    test.write("a.ado", "if 1 {\n");
    let report = test.run(&["format", "--check", "--output-format=json"], b"", 2);
    assert_eq!(report.stderr, b"");
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&report.stdout).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["code"], "invalid-syntax");
    let edit = &rows[1];
    assert_eq!(edit["code"], "unformatted");
    assert_eq!(edit["location"], serde_json::json!({"row":1,"column":8}));
    assert_eq!(edit["end_location"]["column"], 9);
    assert_eq!(edit["fix"]["edits"][0]["content"], " = ");
    assert_eq!(edit["fix"]["applicability"], "safe");
    assert!(edit["noqa_row"].is_null());
    let report = test.run(&["format", "--check", "--output-format=json-lines"], b"", 2);
    let lines: Vec<serde_json::Value> = String::from_utf8(report.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows, lines);
    let report = test.run(
        &["format", "--check", "-q", "--output-format=concise", "b.do"],
        b"",
        1,
    );
    assert_eq!(
        report.stdout,
        b"b.do:1:8: unformatted: File would be reformatted\n"
    );
    let silent = test.run(&["format", "--check", "-s"], b"", 2);
    assert!(silent.stdout.is_empty() && silent.stderr.is_empty());
    assert_eq!(fs::read(test.0.join("b.do")).unwrap(), source.as_bytes());
    assert_eq!(
        test.run(
            &["format", "--check", "--output-format=json", "-"],
            source.as_bytes(),
            1
        )
        .stdout,
        b""
    );
    let result = test.run(&["format", "--output-format=json", "b.do"], b"", 0);
    assert_eq!(result.stdout, b"");
    assert_eq!(
        test.run(
            &["format", "--check", "--output-format=json", "b.do"],
            b"",
            0
        )
        .stdout,
        b"[]"
    );
}

#[test]
fn quiet_logging_keeps_check_diagnostics() {
    let test = CliTest::new();
    for level in ["--quiet", "--silent"] {
        for args in [
            vec!["format", level, "-"],
            vec!["format", level, "--check", "-"],
            vec!["format", level, "--diff", "missing.do"],
        ] {
            let output = test.run(&args, b"if 1 {\n", 2);
            assert!(
                output.stdout.is_empty() && output.stderr.is_empty(),
                "{output:?}"
            );
        }
    }
    test.write("bad.do", "if 1 {\n");
    let output = test.run(&["format", "-q", "--check", "bad.do"], b"", 2);
    assert_eq!(output.stderr, b"");
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("invalid-syntax")
    );
}
