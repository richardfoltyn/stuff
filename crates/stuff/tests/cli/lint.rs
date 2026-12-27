use super::command;
use std::fs;

#[test]
fn check_explicit_files() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(format!("stuff-check-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let path = dir.join("sample.do");
    let check = || {
        command()
            .args(["check", "--quiet", "--output-format", "concise"])
            .arg(&path)
            .output()
    };
    let source = "\u{feff}local π = 2\r\n";
    fs::write(&path, source)?;
    let valid = check()?;
    assert_eq!(valid.status.code(), Some(0));
    assert!(valid.stdout.is_empty() && valid.stderr.is_empty());
    let invalid = "\u{feff}di π \"bad\r\n";
    fs::write(&path, invalid)?;
    let output = check()?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stderr, b"");
    assert_eq!(
        String::from_utf8(output.stdout)?,
        format!(
            "{}:1:6: invalid-syntax Unterminated string\n",
            path.display()
        )
    );
    assert_eq!(fs::read(&path)?, invalid.as_bytes());
    fs::write(&path, b"di 1\r\n\xff")?;
    let output = check()?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stdout)?,
        format!("{}:2:1: invalid-syntax Invalid UTF-8\n", path.display())
    );
    assert_eq!(fs::read(&path)?, b"di 1\r\n\xff");
    fs::remove_dir_all(dir)?;
    Ok(())
}

use super::CliTest;

#[test]
fn lint_stdin() {
    let test = CliTest::new();
    let input = "su π [aw=w]\ngenerate y = x[pw] + 1\n".as_bytes();
    let expected = "su π [aweight=w]\ngenerate y = x[pw] + 1\n".as_bytes();
    let report = test.run(
        &[
            "check",
            "--select",
            "ABR003",
            "--output-format",
            "json",
            "-",
        ],
        input,
        1,
    );
    let diagnostics: serde_json::Value = serde_json::from_slice(&report.stdout).unwrap();
    let d = &diagnostics[0];
    assert_eq!(d["code"], "ABR003");
    assert_eq!(d["location"]["column"], 7);
    assert_eq!(d["end_location"]["column"], 9);
    assert_eq!(d["fix"]["applicability"], "safe");
    assert_eq!(d["fix"]["edits"][0]["content"], "aweight");
    let diff = test.run(&["check", "--select", "ABR003", "--diff", "-"], input, 1);
    assert_eq!(
        diff.stdout,
        "@@ -1,2 +1,2 @@\n-su π [aw=w]\n+su π [aweight=w]\n generate y = x[pw] + 1\n\n".as_bytes()
    );
    assert_eq!(diff.stderr, b"Would fix 1 error.\n");
    let fixed = test.run(&["check", "--select", "ABR003", "--fix", "-"], input, 0);
    assert_eq!(fixed.stdout, expected);
    assert_eq!(fixed.stderr, b"Found 1 error (1 fixed, 0 remaining).\n");
    let stable = test.run(&["check", "--select", "ABR003", "--diff", "-"], expected, 0);
    assert!(stable.stdout.is_empty() && stable.stderr.is_empty());
    let invalid = b"su x [aw=w]\nif 1 {\n";
    assert_eq!(
        test.run(&["check", "--select", "ABR003", "--fix", "-"], invalid, 1)
            .stdout,
        invalid
    );
    assert_eq!(
        test.run(
            &["check", "--select", "ABR003", "--fix", "-"],
            b"di \xff",
            1
        )
        .stdout,
        b"di \xff"
    );
}

#[test]
fn selectors_fixes_and_noqa() {
    let test = CliTest::new();
    let input = b"summarize x [aw=w] // noqa: ABR003\nsummarize x [fw=w]\n";
    test.write("stuff.toml", "[lint]\nunfixable=['ABR003']\n");
    assert_eq!(test.run(&["check", "--fix", "-"], input, 1).stdout, input);
    assert_eq!(
        test.run(&["check", "--fix-only", "-"], input, 0).stdout,
        input
    );
    let fixed = test.run(
        &[
            "check",
            "--fix-only",
            "--fixable",
            "ALL",
            "--exit-non-zero-on-fix",
            "-",
        ],
        input,
        1,
    );
    assert_eq!(
        fixed.stdout,
        b"summarize x [aw=w] // noqa: ABR003\nsummarize x [fweight=w]\n"
    );
    let fixed = test.run(
        &["check", "--isolated", "--fix", "--ignore-noqa", "-"],
        input,
        0,
    );
    assert_eq!(
        fixed.stdout,
        b"summarize x [aweight=w] // noqa: ABR003\nsummarize x [fweight=w]\n"
    );
    for (select, ignore, status) in [
        ("ALL", "ABR", 0),
        ("ABR003", "ABR003", 0),
        ("ABR003", "ABR00", 1),
        ("ABR0", "ALL", 1),
    ] {
        test.run(
            &["check", "--select", select, "--ignore", ignore, "-"],
            input,
            status,
        );
    }
    test.run(&["check", "--exit-zero", "-"], input, 0);
    test.run(&["check", "--ignore", "XYZ003", "-"], input, 2);
    test.run(
        &["check", "--exit-zero", "--exit-non-zero-on-fix", "-"],
        input,
        2,
    );
    test.run(
        &[
            "check",
            "--per-file-ignores",
            "*.ado:ABR",
            "--stdin-filename",
            "virtual.ado",
        ],
        input,
        0,
    );
    test.run(
        &[
            "check",
            "--stdin-filename",
            "virtual.ado",
            "--config",
            "lint.per-file-ignores = { '*.ado' = ['ABR'] }",
        ],
        input,
        0,
    );
    test.run(&["check", "--fix", "--no-fix", "--isolated", "-"], input, 1);
}

#[test]
fn noqa_with_reason() {
    let test = CliTest::new();
    for (marker, suppressed) in [
        ("noqa -- leave as written", true),
        ("NOQA with note: reviewed", true),
        ("noqa : ABR003 -- explanation", true),
        ("noqa: OTHER -- see ABR003", false),
        ("noqaABR003", false),
        ("noqa--invalid", false),
    ] {
        let input = format!("summarize x [aw=w] // {marker}\n");
        let output = test.run(&["check", "--fix", "-"], input.as_bytes(), 0);
        assert_eq!(output.stdout == input.as_bytes(), suppressed, "{marker}");
    }
}

#[test]
fn discovery_and_config() {
    let test = CliTest::new();
    let input = b"summarize x [aw=w]\n";
    for file in [
        "a.do",
        "b.ado",
        "ignored.do",
        "nested/c.do",
        "skip/d.do",
        "z.txt",
    ] {
        test.write(file, input);
    }
    test.write(".ignore", "ignored.do\n");
    test.write(
        "stuff.toml",
        "exclude=['skip']\n[lint]\nignore=['ABR003']\n",
    );
    test.write("nested/stuff.toml", "this is invalid");
    test.write(
        "nested/.stuff.toml",
        "extend='../stuff.toml'\n[lint]\nextend-select=['ABR']\n",
    );
    let listing = test.run(&["check", "--show-files", ".", "a.do", "nested"], b"", 0);
    let names = String::from_utf8(listing.stdout).unwrap();
    let paths: Vec<_> = names
        .lines()
        .map(|line| {
            std::path::Path::new(line)
                .strip_prefix(&test.0)
                .unwrap()
                .to_str()
                .unwrap()
        })
        .collect();
    assert_eq!(paths, ["a.do", "b.ado", "nested/c.do"]);
    let output = test.run(&["check", "--output-format", "json-lines"], b"", 1);
    let record: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        record["filename"]
            .as_str()
            .unwrap()
            .ends_with("nested/c.do")
    );
    test.run(&["check", "--config", "stuff.toml"], b"", 0);
    test.run(&["check", "--config", "lint.ignore=['ABR']"], b"", 0);
    test.run(&["check", "--isolated", "--config", "stuff.toml"], b"", 2);
    test.run(
        &[
            "check",
            "--isolated",
            "--no-respect-gitignore",
            "--exclude",
            "*.ado",
            "--extend-exclude",
            "nested,skip",
            "--output-format",
            "json",
        ],
        b"",
        1,
    );
    test.run(&["check", "--select", "ALL", "skip/d.do"], b"", 1);
    test.run(
        &["check", "--select", "ALL", "--force-exclude", "skip/d.do"],
        b"",
        0,
    );
    test.write("nested/.stuff.toml", "extend='.stuff.toml'");
    test.run(&["check"], b"", 2);
}

#[test]
fn file_diff_and_fix() {
    let test = CliTest::new();
    test.write("file.do", "syntax [aw fw iw pw/]\n");
    let path = test.0.join("file.do");
    let result = test.run(&["check", "--diff", "file.do"], b"", 1);
    assert!(result.stdout.starts_with(b"--- file.do\n+++ file.do\n"));
    assert_eq!(fs::read(&path).unwrap(), b"syntax [aw fw iw pw/]\n");
    test.run(
        &["check", "--fix", "--exit-non-zero-on-fix", "file.do", "."],
        b"",
        1,
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        b"syntax [aweight fweight iweight pweight/]\n"
    );
    test.run(
        &["check", "--fix", "--exit-non-zero-on-fix", "file.do"],
        b"",
        0,
    );
}

#[test]
fn settings_origins_and_precedence() {
    let test = CliTest::new();
    test.write(
        "project/stuff.toml",
        "line-length=100\n[lint]\nper-file-ignores={'data/*.do'=['ABR']}\n",
    );
    test.write("project/data/.stuff.toml", "extend='../stuff.toml'");
    test.write("project/data/file.do", "summarize x [pw=w]\n");
    let settings = test.run(
        &["check", "--show-settings", "project/data/file.do"],
        b"",
        0,
    );
    let output = String::from_utf8(settings.stdout).unwrap();
    assert!(output.contains("formatter.line_width = 100"));
    assert!(output.contains("ABR003 = abbreviated-weight"));
    test.run(&["check", "project/data/file.do"], b"", 0);
    test.run(
        &[
            "check",
            "--config",
            "project/stuff.toml",
            "project/data/file.do",
        ],
        b"",
        1,
    );
    test.run(
        &[
            "check",
            "--config",
            "lint.ignore=['ABR']",
            "--select",
            "ALL",
            "--isolated",
            "project",
        ],
        b"",
        1,
    );
}

#[test]
fn normalize_paths_before_matching_patterns() {
    let test = CliTest::new();
    let input = "if 1 {\nsummarize x [aw=w]\n}\n";
    test.write("generated/a.do", input);
    for pattern in ["./generated", "generated/", "./other/../generated"] {
        test.run(&["check", "--fix", "--exclude", pattern, "."], b"", 0);
        test.run(&["format", "--exclude", pattern, "."], b"", 0);
        assert_eq!(
            fs::read_to_string(test.0.join("generated/a.do")).unwrap(),
            input
        );
    }
    test.run(
        &[
            "check",
            "--per-file-ignores",
            "./generated/*.do:ABR003",
            "generated/a.do",
        ],
        b"",
        0,
    );
    test.run(
        &[
            "check",
            "--per-file-ignores",
            "generated/*.do:ABR003",
            "--stdin-filename",
            "virtual/../generated/a.do",
        ],
        input.as_bytes(),
        0,
    );
    test.write("project[01]/stuff.toml", "exclude=['generated/*.do']\n");
    test.write("project[01]/generated/a.do", input);
    test.run(&["check", "project[01]"], b"", 0);
}

#[cfg(unix)]
#[test]
fn honor_both_names_of_explicit_symlinks() {
    use std::os::unix::fs::symlink;
    let test = CliTest::new();
    let input = "if 1 {\nsummarize x [aw=w]\n}\n";
    test.write("data/real.do", input);
    test.write("alias/stuff.toml", "indent-width=2\n");
    let real = test.0.join("data/real.do");
    let link = test.0.join("alias/link.do");
    symlink(&real, &link).unwrap();
    for path in ["alias/link.do", "data/real.do"] {
        test.run(
            &[
                "check",
                "--fix",
                "--force-exclude",
                "--exclude",
                path,
                "alias/link.do",
            ],
            b"",
            0,
        );
        test.run(
            &[
                "format",
                "--force-exclude",
                "--exclude",
                path,
                "alias/link.do",
            ],
            b"",
            0,
        );
        test.run(
            &[
                "check",
                "--fix",
                "--per-file-ignores",
                &format!("{path}:ABR003"),
                "alias/link.do",
            ],
            b"",
            0,
        );
        assert_eq!(fs::read_to_string(&real).unwrap(), input);
    }
    let report = test.run(
        &["check", "--show-files", "alias/link.do", "data/real.do"],
        b"",
        0,
    );
    assert_eq!(String::from_utf8(report.stdout).unwrap().lines().count(), 1);
    test.run(&["format", "alias/link.do"], b"", 0);
    test.run(&["check", "--fix", "alias/link.do"], b"", 0);
    assert!(link.is_symlink());
    assert_eq!(
        fs::read_to_string(&real).unwrap(),
        "if 1 {\n  summarize x [aweight=w]\n}\n"
    );
}

#[cfg(unix)]
#[test]
fn symlink_directory_respects_nested_patterns() {
    use std::os::unix::fs::symlink;
    let test = CliTest::new();
    test.write("data/real.do", "summarize x [aw=w]\n");
    symlink(test.0.join("data"), test.0.join("alias")).unwrap();
    test.run(&["check", "--exclude", "./alias/*.do", "alias"], b"", 0);
    test.run(&["check", "--exclude", "./data/*.do", "alias"], b"", 0);
    test.run(&["check", "alias"], b"", 1);
}

#[test]
fn failed_write_preserves_bytes() {
    let test = CliTest::new();
    let input = "if 1 {\nsummarize x [pw=w]\n}\n";
    test.write("file.do", input);
    let path = test.0.join("file.do");
    let permissions = fs::metadata(&path).unwrap().permissions();
    let mut readonly = permissions.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&path, readonly).unwrap();
    test.run(&["check", "--fix"], b"", 2);
    test.run(&["format"], b"", 2);
    fs::set_permissions(&path, permissions).unwrap();
    assert_eq!(fs::read_to_string(path).unwrap(), input);
}

#[test]
fn phase_four_rules_are_independent() {
    let test = CliTest::new();
    let input = "*Note\nqui sum x [aw=w], d\n";
    let all = "// Note\nquietly summarize x [aweight=w], detail\n";
    let run = |args: &[&str], text: &str, status| test.run(args, text.as_bytes(), status).stdout;
    assert_eq!(run(&["check", "--fix", "-"], input, 0), all.as_bytes());
    assert_eq!(run(&["check", "--diff", "-"], all, 0), b"");
    for (code, fixed, remaining) in [
        (
            "C001",
            "// Note\nqui sum x [aw=w], d\n",
            "*Note\nquietly summarize x [aweight=w], detail\n",
        ),
        (
            "ABR001",
            "*Note\nquietly summarize x [aw=w], d\n",
            "// Note\nqui sum x [aweight=w], detail\n",
        ),
        (
            "ABR002",
            "*Note\nqui sum x [aw=w], detail\n",
            "// Note\nquietly summarize x [aweight=w], d\n",
        ),
        (
            "ABR003",
            "*Note\nqui sum x [aweight=w], d\n",
            "// Note\nquietly summarize x [aw=w], detail\n",
        ),
    ] {
        for (flag, status) in [("--select", 0), ("--fixable", 1)] {
            assert_eq!(
                run(&["check", "--fix", flag, code, "-"], input, status),
                fixed.as_bytes()
            );
        }
        for (flag, status) in [("--ignore", 0), ("--unfixable", 1)] {
            assert_eq!(
                run(&["check", "--fix", flag, code, "-"], input, status),
                remaining.as_bytes()
            );
        }
        let suppressed = format!("*Note // noqa: {code}\nqui sum x [aw=w], d // noqa: {code}\n");
        assert_eq!(
            run(&["check", "--fix", "--select", code, "-"], &suppressed, 0),
            suppressed.as_bytes()
        );
        assert_ne!(
            run(
                &["check", "--fix", "--select", code, "--ignore-noqa", "-"],
                &suppressed,
                0
            ),
            suppressed.as_bytes()
        );
        let pattern = format!("*.do:{code}");
        assert_eq!(
            run(
                &[
                    "check",
                    "--fix",
                    "--stdin-filename",
                    "test.do",
                    "--per-file-ignores",
                    &pattern,
                    "-"
                ],
                input,
                0
            ),
            remaining.as_bytes()
        );
    }
}

#[test]
fn computed_program_names_protect_calls_and_raw_arguments() {
    let test = CliTest::new();
    let source = r#"local name reg
program define `name'
    display "`0'"
end
reg y x [pw=x], nocons
"#;
    for mode in ["--fix", "--diff"] {
        for unsafe_fixes in ["--no-unsafe-fixes", "--unsafe-fixes"] {
            let output = test.run(&["check", mode, unsafe_fixes, "-"], source.as_bytes(), 0);
            let expected = if mode == "--fix" { source } else { "" };
            assert_eq!(output.stdout, expected.as_bytes());
        }
    }

    // Unknown names can shadow a prefix, a command or a local option table.
    // Independent comments and weight declarations still have safe fixes.
    let source = r#"* Heading
program define demo
    syntax [aw] [, Detail]
end
program define $NAME
    display "`0'"
end
demo, d
qui sum x [aw=w], d
"#;
    let output = test.run(&["check", "--fix", "-"], source.as_bytes(), 0);
    let expected = source
        .replace("* Heading", "// Heading")
        .replace("syntax [aw]", "syntax [aweight]");
    assert_eq!(output.stdout, expected.as_bytes());
}

#[test]
fn partial_program_names_protect_aliases_and_targets() {
    let test = CliTest::new();
    for name in ["r`part'g", "reg`suffix'", "${stem}gress", "re/*x*/g"] {
        let source = format!(
            r#"program define caller
    reg y x [pw=w], nocons
end
program define {name}
    display "`0'"
end
reg y x [pw=w], nocons
su x, d
"#
        );
        let output = test.run(
            &["check", "--fix", "--unsafe-fixes", "-"],
            source.as_bytes(),
            0,
        );
        assert_eq!(
            output.stdout,
            source.replace("su x, d", "summarize x, detail").as_bytes(),
            "{name}"
        );
    }
}

#[test]
fn command_text_applicability() {
    let test = CliTest::new();
    let input = b"qui reg y x [pw=w], nocons l(90)\ndisplay e(cmdline)\n";
    let report = test.run(&["check", "--output-format", "json", "-"], input, 1);
    let diagnostics: Vec<serde_json::Value> = serde_json::from_slice(&report.stdout).unwrap();
    let snapshot: Vec<_> = diagnostics
        .iter()
        .map(|d| {
            assert_eq!(d["fix"]["applicability"], "unsafe");
            let edit = &d["fix"]["edits"][0];
            assert_eq!(edit["location"], d["location"]);
            assert_eq!(edit["end_location"], d["end_location"]);
            (
                d["code"].as_str().unwrap(),
                d["location"]["column"].as_u64().unwrap(),
                d["end_location"]["column"].as_u64().unwrap(),
                edit["content"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        snapshot,
        [
            ("ABR001", 1, 4, "quietly"),
            ("ABR001", 5, 8, "regress"),
            ("ABR003", 14, 16, "pweight"),
            ("ABR002", 21, 27, "noconstant"),
            ("ABR002", 28, 29, "level"),
        ]
    );
    assert_eq!(test.run(&["check", "--fix", "-"], input, 1).stdout, input);
    assert_eq!(
        test.run(&["check", "--fix", "--unsafe-fixes", "-"], input, 0)
            .stdout,
        b"quietly regress y x [pweight=w], noconstant level(90)\ndisplay e(cmdline)\n"
    );
}
