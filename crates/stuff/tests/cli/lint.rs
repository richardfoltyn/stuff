use super::command;
use std::{fs, path::Path};

#[test]
fn check_explicit_files() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(format!("stuff-check-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let path = dir.join("sample.do");
    let check = || {
        command()
            .args([
                "check",
                "--no-cache",
                "--quiet",
                "--output-format",
                "concise",
            ])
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
            "{}:1:6: invalid-syntax: Unterminated string\n",
            path.display()
        )
    );
    assert_eq!(fs::read(&path)?, invalid.as_bytes());
    fs::write(&path, b"di 1\r\n\xff")?;
    let output = check()?;
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(output.stdout)?,
        format!("{}:2:1: invalid-syntax: Invalid UTF-8\n", path.display())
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
        ("noqa-example", false),
        ("noqaλ", false),
        ("noqa.", false),
        ("NOQA\u{2003}-- explanation", true),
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
    let paths: Vec<_> = names.lines().map(Path::new).collect();
    let expected = ["a.do", "b.ado", "nested/c.do"].map(|name| test.0.join(name));
    assert_eq!(paths, expected);
    let output = test.run(&["check", "--output-format", "json-lines"], b"", 1);
    let record: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(Path::new(record["filename"].as_str().unwrap()), expected[2]);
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
fn respect_gitignore_follows_each_project() {
    let test = CliTest::new();
    fs::create_dir(test.0.join(".git")).unwrap();
    test.write(".gitignore", "ignored.do\n");
    test.write("sub/stuff.toml", "respect-gitignore = false\n");
    test.write("sub/ignored.do", "generate x=1\n");
    test.write("sub/nested/stuff.toml", "respect-gitignore = true\n");
    test.write("sub/nested/ignored.do", "generate y=1\n");
    test.write("sub/nested/tracked.do", "summarize y\n");
    test.write("other/ignored.do", "generate z=1\n");
    let files = |args: &[&str]| {
        let output = test.run(&[&["check", "--show-files"], args].concat(), b"", 0);
        String::from_utf8(output.stdout)
            .unwrap()
            .lines()
            .map(std::path::PathBuf::from)
            .collect::<Vec<_>>()
    };
    let expected = ["sub/ignored.do", "sub/nested/tracked.do"].map(|name| test.0.join(name));
    for args in [&["sub"][..], &["."], &["sub", "other"]] {
        assert_eq!(files(args), expected, "{args:?}");
    }
    test.run(&["format", "--check", "sub"], b"", 1);
    assert_eq!(files(&["--respect-gitignore", "."]), &expected[1..]);
    assert_eq!(files(&["--no-respect-gitignore", "."]).len(), 4);

    test.write("stuff.toml", "respect-gitignore = false\n");
    assert_eq!(files(&["sub/nested"]), &expected[1..]);
    assert_eq!(files(&["sub"]), expected);
    test.run(&["format", "--check", "sub/nested"], b"", 0);
}

#[cfg(unix)]
#[test]
fn respect_gitignore_keeps_directory_aliases_across_nested_projects() {
    let test = CliTest::new();
    test.write("data/.ignore", "ignored.do\n");
    test.write("data/stuff.toml", "respect-gitignore = false\n");
    test.write("data/ignored.do", "summarize x\n");
    test.write("data/nested/stuff.toml", "respect-gitignore = true\n");
    test.write("data/nested/ignored.do", "summarize y\n");
    test.write("data/nested/tracked.do", "summarize z\n");
    std::os::unix::fs::symlink("data", test.0.join("link")).unwrap();
    let listing = test.run(&["check", "--show-files", "link"], b"", 0);
    let names = String::from_utf8(listing.stdout).unwrap();
    let expected = ["link/ignored.do", "link/nested/tracked.do"].map(|name| test.0.join(name));
    assert_eq!(names.lines().map(Path::new).collect::<Vec<_>>(), expected);
}

#[test]
fn tool_exclusions_match_directories_below_the_project_root() {
    let test = CliTest::new();
    test.write(
        "stuff.toml",
        "[lint]\nexclude=['vendor']\n[format]\nexclude=['generated']\n",
    );
    let lint = "vendor/sub/deep/a.do";
    let format = "generated/sub/b.ado";
    test.write(lint, "sum x\n");
    test.write(format, "generate x=1\n");
    for force in ["--force-exclude", "--no-force-exclude"] {
        test.run(&["check", force, "."], b"", 0);
        test.run(&["format", "--check", force, "generated"], b"", 0);
        let status = i32::from(force == "--no-force-exclude");
        test.run(&["check", force, lint], b"", status);
        test.run(&["format", "--check", force, format], b"", status);
        test.run(
            &["check", force, "--stdin-filename", lint, "-"],
            b"sum x\n",
            status,
        );
    }
    test.run(&["check", "--add-noqa", "vendor"], b"", 0);
    assert_eq!(fs::read(test.0.join(lint)).unwrap(), b"sum x\n");

    test.write("stuff.toml", "[lint]\nexclude=['vendor/sub']\n");
    test.run(&["check", "vendor/sub"], b"", 0);
    test.write("vendor/sub/stuff.toml", "");
    test.run(&["check", "vendor"], b"", 1);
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
fn invocation_config_beats_discovered_ancestor() {
    let test = CliTest::new();
    test.write("stuff.toml", "");
    test.write(
        "child/stuff.toml",
        "[lint]\nignore=['ABR001']\n[format]\nexclude=['a.do']\n",
    );
    test.write("child/a.do", "gen x=1\n");
    test.write("b.do", "gen y=2\n");
    for args in [&["check", "-n", "--fix", ".."][..], &["format", "-n", ".."]] {
        let output = super::command()
            .current_dir(test.0.join("child"))
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(fs::read(test.0.join("child/a.do")).unwrap(), b"gen x=1\n");
    }
    assert_eq!(fs::read(test.0.join("b.do")).unwrap(), b"generate y = 2\n");
}

#[cfg(unix)]
#[test]
fn linked_config_uses_lexical_paths_and_canonical_cycle_detection() {
    use std::os::unix::fs::symlink;
    let test = CliTest::new();
    test.write(
        "common/stuff.toml",
        "exclude=['./skip.*']\nextend='base.toml'\n",
    );
    test.write("common/base.toml", "");
    test.write(
        "work/base.toml",
        "[lint.per-file-ignores]\n'./hold.do'=['ABR001']\n",
    );
    symlink("../common/stuff.toml", test.0.join("work/stuff.toml")).unwrap();
    for name in ["skip.do", "hold.do", "edit.do"] {
        test.write(&format!("work/{name}"), "sum x\n");
    }
    test.run(&["check", "--fix", "work"], b"", 0);
    assert_eq!(fs::read(test.0.join("work/skip.do")).unwrap(), b"sum x\n");
    assert_eq!(fs::read(test.0.join("work/hold.do")).unwrap(), b"sum x\n");
    assert_eq!(
        fs::read(test.0.join("work/edit.do")).unwrap(),
        b"summarize x\n"
    );
    test.write("work/base.toml", "extend='../common/stuff.toml'");
    let output = test.run(&["check", "work"], b"", 2);
    assert!(String::from_utf8_lossy(&output.stderr).contains("Circular configuration"));
}

#[cfg(unix)]
#[test]
fn overlapping_aliases_intersect_permissions_before_dispatch() {
    use std::os::unix::fs::symlink;
    let test = CliTest::new();
    let original = "gen x=1\n";
    test.write("data/a.do", original);
    test.write(
        "stuff.toml",
        "[lint.per-file-ignores]\n'./link/*.do'=['ABR001']\n[format]\nexclude=['./link/*.do']\n",
    );
    for name in ["alias", "link"] {
        symlink("data", test.0.join(name)).unwrap();
    }
    let path = test.0.join("data/a.do");
    for (inputs, selected) in [
        (&[".", "link"][..], "data/a.do"),
        (&["link", "."], "data/a.do"),
        (&["data", "link"], "data/a.do"),
        (&["link", "data"], "data/a.do"),
        (&["alias", "link", "data"], "alias/a.do"),
        (&["link", "alias"], "alias/a.do"),
        (&["data/a.do", "link/a.do"], "data/a.do"),
        (&["link/a.do", "data/a.do"], "data/a.do"),
    ] {
        let listing = test.run(&[&["check", "--show-files"], inputs].concat(), b"", 0);
        assert_eq!(
            String::from_utf8(listing.stdout).unwrap(),
            format!("{}\n", test.0.join(selected).display())
        );
        for args in [
            &["check", "--fix", "-n"][..],
            &["check", "--fix"],
            &["check", "--add-noqa"],
            &["format", "--force-exclude"],
        ] {
            test.run(&[args, inputs].concat(), b"", 0);
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
        }
    }
    // A cached result for aliases cannot suppress an unrestricted call.
    test.run(&["check", "--fix", "data"], b"", 0);
    test.run(&["format", "data"], b"", 0);
    assert_eq!(fs::read_to_string(path).unwrap(), "generate x = 1\n");
}

#[cfg(unix)]
#[test]
fn explicit_file_aliases_keep_every_fix_restriction() {
    use std::os::unix::fs::symlink;
    let test = CliTest::new();
    test.write("data/a.do", "sum x\n");
    test.write("links/stuff.toml", "[lint]\nunfixable=['ABR001']\n");
    symlink("../data/a.do", test.0.join("links/b.do")).unwrap();
    for paths in [["data/a.do", "links/b.do"], ["links/b.do", "data/a.do"]] {
        test.run(&["check", "--fix", paths[0], paths[1]], b"", 1);
        test.run(
            &[
                "check",
                "--fix",
                "--force-exclude",
                "--exclude",
                "./links/*.do",
                paths[0],
                paths[1],
            ],
            b"",
            0,
        );
        assert_eq!(fs::read(test.0.join("data/a.do")).unwrap(), b"sum x\n");
    }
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

#[cfg(any(unix, windows))]
#[test]
fn honor_both_names_of_explicit_symlinks() {
    #[cfg(unix)]
    use std::os::unix::fs::symlink;
    #[cfg(windows)]
    use std::os::windows::fs::symlink_file as symlink;
    let test = CliTest::new();
    let input = "if 1 {\nsummarize x [aw=w]\n}\n";
    test.write("data/real.do", input);
    test.write("alias/stuff.toml", "indent-width=2\n");
    let real = test.0.join("data").join("real.do");
    let link = test.0.join("alias").join("link.do");
    let result = symlink(&real, &link);
    // Creating file links requires developer mode or the symlink privilege.
    #[cfg(windows)]
    if result
        .as_ref()
        .is_err_and(|error| error.raw_os_error() == Some(1314))
    {
        return;
    }
    result.unwrap();
    test.write(
        "config.toml",
        "[lint]\nexclude=['data']\n[format]\nexclude=['data/*.do']\n",
    );
    for (flag, value) in [
        ("--config", "config.toml"),
        ("--exclude", "data/*.do"),
        ("--per-file-ignores", "data/*.do:ABR003"),
    ] {
        test.run(&["check", flag, value, "alias/link.do"], b"", 0);
    }
    test.run(
        &["format", "--check", "--config=config.toml", "alias/link.do"],
        b"",
        0,
    );
    let report = test.run(
        &["check", "--show-settings", "data/real.do", "alias/link.do"],
        b"",
        0,
    );
    let settings = String::from_utf8(report.stdout).unwrap();
    assert_eq!(
        settings.matches("Also applying restrictions for:").count(),
        1
    );
    assert!(settings.contains(&real.display().to_string()));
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

    for name in ["alias", "data"] {
        test.write("stuff.toml", format!("[lint]\nexclude=['{name}']\n"));
        test.run(&["check", "alias"], b"", 0);
    }
    test.write("stuff.toml", "[format]\nexclude=['data']\n");
    test.write("data/real.do", "generate x=1\n");
    test.run(&["format", "--check", "alias/real.do"], b"", 0);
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
fn protected_source_is_untouched_by_every_write_mode() {
    let test = CliTest::new();
    for protected in [
        "set obs 1\nif 1 input str10 name\nsum\ndisplay name[1]\n",
        "set obs 2\nquietly input str10 name\nsum\n* data",
        "if 1 quietly inp str10 name\nsum\n* data\nend\n",
        "if 1 mata: 1 + /*\n*/ 2\ndisplay \"REACHED\"\n",
        "mata {\nsum = 42\nsum\n}\n",
        "mata:\nsum = 42\nsum\n/* close */ end mata\n",
        "quietly _byobs {\n   * note\n   update y = x+1\n} if x>1 in 2/4\n",
        "program define demo\nend\nexit\n\n  * e(cmdline)\ngen y=1\nprogram notes\n}",
    ] {
        for (command, first, last) in [
            (
                &["check", "--fix", "sample.do"][..],
                "gen x=1+2",
                "generate x=1+2",
            ),
            (
                &["check", "--add-noqa", "sample.do"],
                "gen x=1+2",
                "gen x=1+2  // noqa: ABR001",
            ),
            (&["format", "sample.do"], "gen x=1+2", "gen x = 1 + 2"),
        ] {
            test.write("sample.do", format!("{first}\n{protected}"));
            test.run(command, b"", 0);
            assert_eq!(
                fs::read_to_string(test.0.join("sample.do")).unwrap(),
                format!("{last}\n{protected}")
            );
        }
    }
    let invalid = "gen x=1\nmata: 1 + /*\nsum\n";
    test.write("sample.do", invalid);
    test.run(&["check", "--fix", "sample.do"], b"", 1);
    test.run(&["check", "--add-noqa", "sample.do"], b"", 2);
    test.run(&["format", "sample.do"], b"", 2);
    assert_eq!(
        fs::read_to_string(test.0.join("sample.do")).unwrap(),
        invalid
    );
}

#[test]
fn macro_suffix_is_not_a_command() {
    let test = CliTest::new();
    let input = "scalar old = 1\nlocal base ol\nif `base'd display 123\nif ${base}d  gen y=1\nif `base' d x\n";
    let fixed = test.run(&["check", "--fix", "-"], input.as_bytes(), 0);
    assert_eq!(
        fixed.stdout,
        input.replace(" d x", " describe x").as_bytes()
    );
    let formatted = test.run(&["format", "-"], input.as_bytes(), 0);
    assert_eq!(formatted.stdout, input.as_bytes());
}

#[test]
fn modifiers_and_delimiter_forms_keep_command_boundaries() {
    let test = CliTest::new();
    let source = b"cap noi\ndisplay _rc\n#delimit\ndisplay 1\n+ 2;\n#d cr;\n*note\nsum x\n";
    assert_eq!(
        test.run(&["check", "--fix", "-"], source, 0).stdout,
        b"cap noi\ndisplay _rc\n#delimit\ndisplay 1\n+ 2;\n#d cr;\n// note\nsummarize x\n"
    );
}

#[test]
fn star_fixes_do_not_change_formatter_scope() {
    let test = CliTest::new();
    let input = "// fmt: off\n* fmt: on\ngenerate text = `left' + a+b + `right'\n// fmt: on\n*fmt:off\n*ordinary\ngenerate y=1\n";
    let fixed = input.replace("*ordinary", "// ordinary");
    let output = test.run(&["check", "--fix", "-"], input.as_bytes(), 0);
    assert_eq!(output.stdout, fixed.as_bytes());
    let formatted = test.run(&["format", "-"], &output.stdout, 0);
    assert_eq!(formatted.stdout, fixed.replace("y=1", "y = 1").as_bytes());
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

#[test]
fn deferred_results_preserve_later_commands_and_weights() {
    let test = CliTest::new();
    let program = "program define show_result\n    display e(cmdline)\nend";
    let mata = r#"void show_result() { printf("%s", st_global("e(cmdline)")) }"#;
    let local = "local check display e(cmdline)";
    let global = "global check display e(cmdline)";
    for (definition, call) in [
        (local.to_owned(), "`check'"),
        (local.to_owned(), "if 1 `check'"),
        (local.to_owned(), "qui `check'"),
        (global.to_owned(), "$check"),
        (global.to_owned(), "${check}"),
        (r#"local check display "\`e(cmdline)'""#.to_owned(), "`check'"),
        (format!("if 1 {program}"), "show_result"),
        (format!("if 0 display 0\nelse {program}"), "show_result"),
        (format!("if 1 if 1 {program}"), "show_result"),
        (format!("mata:\n{mata}\nend"), "mata: show_result()"),
        (format!("mata {{\n{mata}\n}}"), "mata: show_result()"),
        (
            "python:\nfrom sfi import Macro\ndef show_result():\n    print(Macro.getGlobal('e(cmdline)'))\nend".to_owned(),
            "python: show_result()",
        ),
    ] {
        let commands = format!("reg y x [aw=w+1], nocons\n{call}\n");
        let source = format!("{definition}\n{commands}");
        let input = source.as_bytes();
        let fixed = test.run(&["check", "--select", "ABR", "--fix", "-"], input, 1);
        assert_eq!(fixed.stdout, input, "{definition}");
        assert!(String::from_utf8_lossy(&fixed.stderr).contains("3 unsafe fixes available"));

        // A weight-only read must protect the expression on its own.
        for source in [source.replace("cmdline", "wexp"), source] {
            let formatted = test.run(&["format", "-"], source.as_bytes(), 0);
            assert!(formatted.stdout.ends_with(commands.as_bytes()), "{source}");
        }
    }
}

#[test]
fn ordinary_macro_arguments_do_not_defer_result_reads() {
    let test = CliTest::new();
    let input = b"local x 1\nreg y   x\ndisplay e(cmdline)\ndisplay `x'\nsum   z\n";
    let fixed = test.run(&["check", "--fix", "-"], input, 1);
    assert_eq!(
        fixed.stdout,
        b"local x 1\nreg y   x\ndisplay e(cmdline)\ndisplay `x'\nsummarize   z\n"
    );
    let formatted = test.run(&["format", "-"], input, 0);
    assert_eq!(
        formatted.stdout,
        b"local x 1\nreg y   x\ndisplay e(cmdline)\ndisplay `x'\nsum z\n"
    );
}

#[test]
fn automatic_suppressions() {
    let test = CliTest::new();
    let input = concat!(
        "* note\r\n",
        "qui sum x, d  // original\r\n",
        "reg y x [pw=w] // noqa: ABR001 -- see https://example.com\r\n",
        "reg y /// keep\r\n    x, nocons\r\n",
        "di 1 // fmt: skip\r\n",
        "#d ;\r\ngen x=1; reg y x, nocons;\r\n",
        "reg y x\r\n, l(90);\r\n#d cr\r\n",
        "display \"// noqa: ABR001\"\r\n",
        "mata:\r\nsum x\r\nend\r\n",
        "sum x"
    );
    test.write("file.do", input);
    let args = ["check", "--add-noqa=legacy"];
    let result = test.run(&args, b"", 0);
    assert_eq!(result.stdout, b"");
    let log = String::from_utf8(result.stderr).unwrap();
    assert!(log.contains("Added 8 noqa directives."), "{log}");
    for row in [4, 6] {
        assert!(log.contains(&format!("file.do:{row}")));
    }
    let path = test.0.join("file.do");
    let changed = fs::read_to_string(&path).unwrap();
    assert_eq!(
        changed,
        concat!(
            "* note  // noqa: C001 -- legacy\r\n",
            "qui sum x, d  // noqa: ABR001, ABR002 -- legacy  // original\r\n",
            "reg y x [pw=w] // noqa: ABR001, ABR003 -- see https://example.com\r\n",
            "reg y /// keep\r\n    x, nocons  // noqa: ABR002 -- legacy\r\n",
            "di 1 // fmt: skip\r\n",
            "#d ;\r\ngen x=1; reg y x, nocons;  // noqa: ABR001, ABR002 -- legacy\r\n",
            "reg y x  // noqa: ABR001 -- legacy\r\n, l(90);  // noqa: ABR002 -- legacy\r\n#d cr\r\n",
            "display \"// noqa: ABR001\"\r\n",
            "mata:\r\nsum x\r\nend\r\n",
            "sum x  // noqa: ABR001 -- legacy"
        )
    );
    test.run(&args, b"", 0);
    assert_eq!(fs::read_to_string(&path).unwrap(), changed);
    for (extra, count) in [("", 2), ("--ignore-noqa", 15)] {
        let mut flags = vec!["check", "--output-format=json"];
        if !extra.is_empty() {
            flags.push(extra);
        }
        let output = test.run(&flags, b"", 1);
        let rows: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(rows.len(), count);
    }
}

#[test]
fn add_noqa_with_reason_in_star_comments() {
    let test = CliTest::new();
    for reason in ["see ///", "see /*"] {
        test.write(
            "stars.do",
            concat!(
                "* noqa: ABR001\n",
                "* note // noqa: ABR001\n",
                "* \"a // noqa: ABR001\"\n",
                "* /* // noqa: ABR001 */\n",
                "display 1\n",
            ),
        );
        test.write("eof.do", "* noqa: ABR001");
        let expected = format!(
            "* noqa: ABR001, C001 // {reason}\n\
             * note // noqa: ABR001, C001 -- {reason}\n\
             * \"a // noqa: ABR001\"  // noqa: C001 -- {reason}\n\
             * /* // noqa: ABR001 */  // noqa: C001 -- {reason}\n\
             display 1\n"
        );
        let eof = format!("* noqa: ABR001, C001 // {reason}");
        for _ in 0..2 {
            test.run(&["check", &format!("--add-noqa={reason}")], b"", 0);
            assert_eq!(
                fs::read_to_string(test.0.join("stars.do")).unwrap(),
                expected
            );
            assert_eq!(fs::read_to_string(test.0.join("eof.do")).unwrap(), eof);
        }
        // A later command must remain executable even at a former EOF.
        test.write("eof.do", format!("{eof}\nsum x\n"));
        test.run(&["format", "--check"], b"", 0);
        let output = test.run(&["check"], b"", 1);
        assert!(String::from_utf8(output.stdout).unwrap().contains("ABR001"));
    }
}

#[test]
fn automatic_suppressions_skip_line_literals() {
    let test = CliTest::new();
    let literals = concat!(
        "di \"hello\r\n",
        "la var x \"my label\n",
        "di `\"hello\"\n",
        "loc x `\"a `\"b\"'\n",
        "loc x hello\"\n",
        "ret loc x hello\"\n",
        "qui if 1 {\"\n}\n",
        "* \"unclosed // noqa: ABR001\n",
    );
    let closed = concat!(
        "di \"hello\"\n",
        "di \"\"\n",
        "di \"hello`\"\n",
        "di \"`\"\n",
        "di `\"hello\"'\n",
        "di `\"\"'\n",
    );
    test.write("mixed.do", format!("{literals}{closed}"));
    test.write("other.do", "sum x\ndi \"no newline");
    let result = test.run(&["check", "--add-noqa"], b"", 0);
    let log = String::from_utf8(result.stderr).unwrap();
    for row in (1..=7).chain([9]) {
        assert!(log.contains(&format!("Skipped mixed.do:{row} ")), "{log}");
    }
    assert!(log.contains("Skipped other.do:2 "), "{log}");
    assert!(log.contains("Added 7 noqa directives."), "{log}");
    assert_eq!(
        fs::read_to_string(test.0.join("mixed.do")).unwrap(),
        format!("{literals}{}", closed.replace('\n', "  // noqa: ABR001\n"))
    );
    assert_eq!(
        fs::read_to_string(test.0.join("other.do")).unwrap(),
        "sum x  // noqa: ABR001\ndi \"no newline"
    );
}

#[test]
fn suppression_guard_and_selection() {
    let test = CliTest::new();
    test.write("file.do", "reg y x [aw=w], nocons\n");
    test.run(&["check", "--add-noqa=bad\nreason"], b"", 2);
    test.run(&["check", "--add-noqa", "--select=ABR003"], b"", 0);
    assert_eq!(
        fs::read(test.0.join("file.do")).unwrap(),
        b"reg y x [aw=w], nocons  // noqa: ABR003\n"
    );
    test.run(&["check", "--select=ABR003"], b"", 0);
    test.run(&["check", "--ignore-noqa"], b"", 1);
    for text in [
        "reg y x\nif 1 {\n",
        "reg y /* note\n*/ x\n",
        "#d ;\nsum y; *! metadata;\n#d cr\n",
    ] {
        test.write("file.do", text);
        test.run(
            &["check", "--add-noqa"],
            b"",
            if text.contains('{') { 2 } else { 0 },
        );
        assert_eq!(fs::read_to_string(test.0.join("file.do")).unwrap(), text);
    }
}

#[test]
fn add_noqa_leaves_output_file_untouched() {
    let test = CliTest::new();
    test.write("report.txt", "previous report\n");
    for from_env in [false, true] {
        for report in ["report.txt", "new/report.txt", "sample.do"] {
            test.write("sample.do", "sum x\n");
            let mut cmd = command();
            cmd.current_dir(&test.0)
                .args(["check", "--isolated", "--add-noqa", "sample.do"]);
            if from_env {
                cmd.env("STUFF_OUTPUT_FILE", report);
            } else {
                cmd.args(["--output-file", report]);
            }
            let output = cmd.output().unwrap();
            assert!(output.status.success(), "{output:?}");
            assert_eq!(output.stdout, b"");
            assert_eq!(output.stderr, b"Added 1 noqa directive.\n");
            assert_eq!(
                fs::read(test.0.join("sample.do")).unwrap(),
                b"sum x  // noqa: ABR001\n"
            );
            assert_eq!(
                fs::read(test.0.join("report.txt")).unwrap(),
                b"previous report\n"
            );
            assert!(!test.0.join("new").exists());
        }
    }
}

#[test]
fn statistics_and_output_file() {
    let test = CliTest::new();
    let source = b"* test\nqui sum x, d\n";
    test.write("data.do", source);
    let stats = test.run(&["check", "-q", "--statistics"], b"", 1);
    assert_eq!(stats.stdout,b"2\tABR001\t[*] abbreviated-command\n1\tABR002\t[*] abbreviated-option\n1\tC001  \t[*] star-comment\n");
    let stats = test.run(
        &[
            "check",
            "--statistics",
            "--output-format=json",
            "--unfixable=C",
            "-",
        ],
        source,
        1,
    );
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&stats.stdout).unwrap();
    assert_eq!(
        rows[0],
        serde_json::json!({"code":"ABR001","name":"abbreviated-command","count":2,"fixable":true,"fixable_count":2})
    );
    assert_eq!(rows[2]["fixable"], false);
    test.run(
        &["check", "--statistics", "--output-format=json-lines"],
        source,
        2,
    );
    let file = test.0.join("build/report");
    let output = test.run(&["check", "--color=always", "-o", "build/report"], b"", 1);
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
    assert_eq!(
        fs::read(&file).unwrap(),
        test.run(&["check", "--color=never"], b"", 1).stdout
    );
    let diff = test.run(&["check", "--diff", "-o", "build/report"], b"", 1);
    assert!(diff.stdout.starts_with(b"--- data.do"));
    assert_eq!(fs::read(&file).unwrap(), b"Would fix 4 errors.\n");
    test.run(
        &["check", "--show-files", "--output-file=build/report"],
        b"",
        0,
    );
    assert!(fs::read(&file).unwrap().ends_with(b"data.do\n"));
    let fixed = test.run(&["check", "--fix", "-o", "build/report", "-"], source, 0);
    assert_eq!(fixed.stdout, b"// test\nquietly summarize x, detail\n");
    assert_eq!(fixed.stderr, b"");
    assert_eq!(
        fs::read(&file).unwrap(),
        b"Found 4 errors (4 fixed, 0 remaining).\n"
    );
    assert_eq!(fs::read(test.0.join("data.do")).unwrap(), source);
}

#[test]
fn stdin_fixes_write_reports_to_output_file() {
    let test = CliTest::new();
    let input = b"gen x = 1\n* old comment\n";
    let fixed = b"generate x = 1\n* old comment\n";
    let run = |args: &[&str], status, stdout: &[u8]| {
        let mut flags = vec!["check", "--unfixable=C001", "--output-file=report"];
        flags.extend_from_slice(args);
        let output = test.run(&flags, input, status);
        assert_eq!(output.stdout, stdout);
        assert_eq!(output.stderr, b"");
        fs::read(test.0.join("report")).unwrap()
    };

    let report = run(&["--fix", "--output-format=json", "-"], 1, fixed);
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&report).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["code"], "C001");
    assert_eq!(
        run(
            &["--fix", "--statistics", "--stdin-filename=stdin.do"],
            1,
            fixed
        ),
        b"1\tC001\tstar-comment\nFound 2 errors (1 fixed, 1 remaining).\n"
    );
    assert_eq!(run(&["--fix-only", "-"], 0, fixed), b"Fixed 1 error.\n");
    let diff = b"@@ -1,2 +1,2 @@\n-gen x = 1\n+generate x = 1\n * old comment\n\n";
    assert_eq!(run(&["--diff", "-"], 1, diff), b"Would fix 1 error.\n");
}

#[test]
fn verbosity_color_and_output_environment() {
    let test = CliTest::new();
    let source = b"sum x\n";
    let silent = test.run(&["check", "-s", "-"], source, 1);
    assert!(silent.stdout.is_empty() && silent.stderr.is_empty());
    assert_eq!(
        test.run(&["check", "--silent", "--fix", "-"], source, 0)
            .stdout,
        b"summarize x\n"
    );
    let verbose = test.run(
        &["check", "-v", "--isolated", "--color=always", "-"],
        source,
        1,
    );
    assert!(
        verbose.stdout.contains(&27)
            && String::from_utf8(verbose.stderr)
                .unwrap()
                .contains("Isolated")
    );
    test.write("data.do", source);
    let result = command()
        .current_dir(&test.0)
        .env("STUFF_OUTPUT_FILE", "lint.log")
        .env("STUFF_OUTPUT_FORMAT", "json-lines")
        .env("FORCE_COLOR", "1")
        .arg("check")
        .output()
        .unwrap();
    assert_eq!(result.stdout, b"");
    let row: serde_json::Value =
        serde_json::from_slice(&fs::read(test.0.join("lint.log")).unwrap()).unwrap();
    assert_eq!(row["code"], "ABR001");
}

#[test]
fn ignored_rules_carry_over_unrelated_layers_until_explicit_reset() {
    let test = CliTest::new();
    test.write("base.toml", "[lint]\nselect=[]\nignore=['ABR001']\n");
    test.write("mid.toml", "extend='base.toml'\nline-length=100\n");
    test.write("child.toml", "extend='mid.toml'\n[lint]\nselect=['ALL']\n");
    let check = ["check", "--config=child.toml", "-"];
    let source = b"sum x\n";
    test.run(&check, source, 0);
    test.run(
        &[
            "check",
            "--config=base.toml",
            "--config=line-length=100",
            "--select=ALL",
            "-",
        ],
        source,
        0,
    );

    test.write(
        "mid.toml",
        "extend='base.toml'\n[lint]\nselect=[]\nignore=[]\n",
    );
    test.run(&check, source, 1);
}

#[test]
fn unfixable_rules_carry_over_ignore_only_layer() {
    let test = CliTest::new();
    test.write("base.toml", "[lint]\nfixable=[]\nunfixable=['ABR001']\n");
    test.write("mid.toml", "extend='base.toml'\n[lint]\nignore=['C001']\n");
    test.write("child.toml", "extend='mid.toml'\n[lint]\nfixable=['ALL']\n");
    let fixed = test.run(
        &["check", "--config=child.toml", "--fix", "-"],
        b"sum x [aw=w]\n",
        1,
    );
    assert_eq!(fixed.stdout, b"sum x [aweight=w]\n");
}

#[test]
fn layer_priority_and_boolean_overrides() {
    let test = CliTest::new();
    test.write(
        "stuff.toml",
        "fix=true\nshow-fixes=true\n[lint]\nselect=[]\nignore=['ABR003']\n",
    );
    test.write(
        "sub/stuff.toml",
        "extend='../stuff.toml'\n[lint]\nselect=['ALL']\n",
    );
    let source = b"reg y x [pw=w], nocons\n";
    let report = test.run(
        &[
            "check",
            "--stdin-filename=sub/data.do",
            "--no-fix",
            "--config",
            "output-format='concise'",
            "--config",
            "output-format='json'",
        ],
        source,
        1,
    );
    let report = String::from_utf8(report.stdout).unwrap();
    assert!(
        report.contains("ABR001") && !report.contains("ABR003") && !report.contains("filename")
    );
    let fixed = test.run(
        &[
            "check",
            "--stdin-filename=sub/data.do",
            "--select=ALL",
            "--fix",
            "--no-show-fixes",
            "--no-fix-only",
            "--no-unsafe-fixes",
        ],
        source,
        0,
    );
    assert_eq!(fixed.stdout, b"regress y x [pweight=w], noconstant\n");
    assert!(!String::from_utf8(fixed.stderr).unwrap().contains("Fixed"));
}

#[test]
fn report_destination_cannot_overwrite_input() {
    let test = CliTest::new();
    let source = b"sum x\n";
    test.write("sample.do", source);
    test.run(&["check", "-o", "./sample.do", "sample.do"], b"", 2);
    test.run(&["check", "--diff", "-o", "sample.do"], b"", 2);
    test.run(&["check", "--fix", "-o", "sample.do/report"], b"", 2);
    assert_eq!(fs::read(test.0.join("sample.do")).unwrap(), source);
    let result = test.run(&["check", "--color=always", "--diff", "sample.do"], b"", 1);
    assert!(result.stdout.contains(&27));
}

#[test]
fn report_hard_links_rejected_before_writes() {
    let test = CliTest::new();
    let source = b"sum x\n";
    test.write("src/sample.do", source);
    let path = test.0.join("src/sample.do");
    fs::hard_link(&path, test.0.join("report.txt")).unwrap();
    let redirected = super::command()
        .current_dir(&test.0)
        .args(["check", "-o", "report.txt", "-"])
        .stdin(fs::File::open(&path).unwrap())
        .output()
        .unwrap();
    assert_eq!(redirected.status.code(), Some(2));
    assert_eq!(fs::read(&path).unwrap(), source);
    for args in [
        &["check", "-o", "report.txt", "src/sample.do"][..],
        &["check", "--fix", "-o", "report.txt", "src"],
        &["check", "--show-files", "-o", "report.txt", "src"],
        &["check", "--show-settings", "-o", "report.txt", "src"],
        &[
            "check",
            "--stdin-filename",
            "src/sample.do",
            "-o",
            "report.txt",
        ],
    ] {
        test.run(args, b"", 2);
        assert_eq!(fs::read(&path).unwrap(), source);
        assert_eq!(fs::read(test.0.join("report.txt")).unwrap(), source);
    }
    test.run(&["check", "--add-noqa", "-o", "report.txt", "src"], b"", 0);
    assert_eq!(fs::read(&path).unwrap(), b"sum x  // noqa: ABR001\n");
    assert_eq!(fs::read(test.0.join("report.txt")).unwrap(), source);
}

#[cfg(unix)]
#[test]
fn newly_resolvable_report_symlink_cannot_overwrite_input() {
    let source = "sum x\n";
    for input in ["src/sample.do", "src"] {
        for (flag, status, expected) in [
            ("--fix", 2, source),
            ("--add-noqa", 0, "sum x  // noqa: ABR001\n"),
            ("-n", 2, source),
        ] {
            let test = CliTest::new();
            test.write("src/sample.do", source);
            std::os::unix::fs::symlink("src/sample.do", test.0.join("report")).unwrap();
            test.run(
                &[
                    "check",
                    "--isolated",
                    flag,
                    "-o",
                    "missing/../report",
                    input,
                ],
                b"",
                status,
            );
            assert_eq!(
                fs::read_to_string(test.0.join("src/sample.do")).unwrap(),
                expected
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn report_symlinks_and_devices() {
    use std::os::unix::fs::symlink;
    let test = CliTest::new();
    let source = b"sum x\n";
    test.write("src/sample.do", source);
    let path = test.0.join("src/sample.do");
    symlink(&path, test.0.join("report.txt")).unwrap();
    symlink(test.0.join("src"), test.0.join("alias")).unwrap();
    test.run(&["check", "--fix", "-o", "report.txt", "src"], b"", 2);
    test.run(&["check", "-o", "alias/new.ado", "src"], b"", 2);
    test.run(&["check", "-o", "/dev/null", "src"], b"", 1);
    assert_eq!(fs::read(path).unwrap(), source);
    assert!(!test.0.join("src/new.ado").exists());
}

#[test]
fn missing_reports_must_not_create_inputs() {
    let test = CliTest::new();
    test.write("src/input.ado", "sum x\n");
    test.run(&["check", "-o", "missing.do/report", "missing.do"], b"", 2);
    assert!(!test.0.join("missing.do").exists());
    for (input, output) in [
        ("missing.do", "./missing.do"),
        ("src", "src/new.do"),
        ("src", "src/nested/new.ado"),
    ] {
        test.run(&["check", "-o", output, input], b"", 2);
        assert!(!test.0.join(output).exists());
    }
    test.run(
        &["check", "--stdin-filename", "new.do", "-o", "new.do"],
        b"",
        2,
    );
    assert!(!test.0.join("new.do").exists());
}

#[test]
fn report_survives_invalid_invocations_and_loses_stale_tail_on_success() {
    let test = CliTest::new();
    let previous = "previous report\n".repeat(32);
    let path = test.0.join("result.txt");
    test.write("result.txt", &previous);
    test.write("good.do", "display 1\n");
    test.write("bad.do", "generate x =\n");
    for args in [
        ["--add-noqa", "-"],
        ["--add-noqa=broken\nreason", "good.do"],
        ["--add-noqa", "bad.do"],
        ["--show-files", "missing.do"],
        ["--show-settings", "missing.do"],
    ] {
        test.run(&["check", "-o", "result.txt", args[0], args[1]], b"", 2);
        assert_eq!(fs::read_to_string(&path).unwrap(), previous);
    }
    test.run(&["check", "-o", "result.txt", "good.do"], b"", 0);
    assert_eq!(fs::read_to_string(&path).unwrap(), "All checks passed!\n");
}

#[test]
fn mixed_fix_statistics_and_hints() {
    let test = CliTest::new();
    let input = b"sum x\ndisplay r(cmdline)\nsum y\n";
    let args = ["check", "--statistics", "-"];
    let result = test.run(&args, input, 1);
    let summary = String::from_utf8(result.stdout).unwrap();
    assert!(summary.starts_with("2\tABR001\t[-] abbreviated-command"));
    assert!(summary.contains("1 unsafe fix available"));
    let disabled = test.run(
        &["check", "--no-unsafe-fixes", "--statistics", "-"],
        input,
        1,
    );
    assert!(
        !String::from_utf8(disabled.stdout)
            .unwrap()
            .contains("unsafe")
    );
    let fixed = test.run(&["check", "--fix", "--show-fixes", "-"], input, 1);
    assert!(
        String::from_utf8(fixed.stderr)
            .unwrap()
            .contains("1 × ABR001")
    );
}

#[test]
fn exclusions_and_negated_patterns() {
    let test = CliTest::new();
    test.write("a.do", "sum x\n");
    test.write("b.ado", "sum x\n");
    test.write(".ignore", "a.do\n");
    test.write("stuff.toml", "force-exclude=true\nexclude=['b.ado']\n");
    test.run(&["check", "--no-force-exclude", "b.ado"], b"", 1);
    test.run(
        &["check", "--no-force-exclude", "--force-exclude", "b.ado"],
        b"",
        0,
    );
    test.run(
        &["check", "--no-respect-gitignore", "--respect-gitignore"],
        b"",
        0,
    );
    test.run(&["check", "--no-respect-gitignore"], b"", 1);
    test.run(
        &[
            "check",
            "--no-respect-gitignore",
            "--per-file-ignores=!*.ado:ABR",
        ],
        b"",
        0,
    );
    test.run(
        &[
            "check",
            "--no-respect-gitignore",
            "--per-file-ignores=!*.do:ABR",
        ],
        b"",
        1,
    );
    test.run(
        &[
            "check",
            "--no-respect-gitignore",
            "--per-file-ignores=*.ado:C",
            "--extend-per-file-ignores=*.do:ABR001",
        ],
        b"",
        0,
    );
}

#[test]
fn suppression_explanations_never_select_additional_rules() {
    let test = CliTest::new();
    for comment in [
        "//note ABR001",
        "// ABR001",
        "// noqa: ABR002\t-- ABR001",
        "//noqa: ABR002\t//note ABR001",
        "// noqa: ABR002 -- see https://example.org",
    ] {
        test.write("file.do", format!("reg y x [pw=w]   {comment}\n"));
        let add = ["check", "--select=ABR003", "--add-noqa"];
        test.run(&add, b"", 0);
        let path = test.0.join("file.do");
        let saved = fs::read_to_string(&path).unwrap();
        assert!(saved.contains("ABR003"));
        let note = comment
            .split_once("ABR002")
            .map_or(comment, |(_, note)| note);
        assert!(saved.trim_end().ends_with(note));
        let report = test.run(&["check", "--output-format=json"], b"", 1);
        let findings: Vec<serde_json::Value> = serde_json::from_slice(&report.stdout).unwrap();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0]["code"], "ABR001");
        test.run(&add, b"", 0);
        assert_eq!(fs::read_to_string(&path).unwrap(), saved);
    }
}

#[test]
fn noqa_codes_with_unicode_whitespace() {
    let test = CliTest::new();
    for (space, marker) in [('\u{00a0}', "--"), ('\u{2003}', "//")] {
        let line = format!("sum x [aw=w], d // noqa:{space}ABR002{space}ABR003");
        let note = format!("{space}{marker} ABR001\n");
        test.write("file.do", format!("{line}{note}"));

        let report = test.run(&["check", "--output-format=json"], b"", 1);
        let findings: Vec<serde_json::Value> = serde_json::from_slice(&report.stdout).unwrap();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0]["code"], "ABR001");

        test.run(&["check", "--add-noqa"], b"", 0);
        assert_eq!(
            fs::read_to_string(test.0.join("file.do")).unwrap(),
            format!("{line}, ABR001{note}")
        );
        test.run(&["check"], b"", 0);
    }
}

#[test]
fn suppression_preflight_checks_every_input_before_writing() {
    let test = CliTest::new();
    let input = "sum x\n";
    test.write("a.do", input);
    test.write("b.do", "generate y =\n");
    test.write("c.do", input);
    let path = test.0.join("c.do");
    let permissions = fs::metadata(&path).unwrap().permissions();
    let mut readonly = permissions.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&path, readonly.clone()).unwrap();

    let output = test.run(
        &["check", "--add-noqa", "missing.do", "c.do", "a.do", "b.do"],
        b"",
        2,
    );
    let report = String::from_utf8(output.stderr).unwrap();
    assert!(report.contains("No source files changed"));
    assert!(report.find("b.do").unwrap() < report.find("c.do").unwrap());
    assert!(report.find("c.do").unwrap() < report.find("missing.do").unwrap());
    for bad in ["missing.do", "c.do", "b.do"] {
        test.run(&["check", "--add-noqa", "a.do", bad], b"", 2);
        assert_eq!(fs::read_to_string(test.0.join("a.do")).unwrap(), input);
    }

    // A read-only file without pending changes does not block the batch.
    fs::set_permissions(&path, permissions.clone()).unwrap();
    test.write("c.do", "summarize x\n");
    fs::set_permissions(&path, readonly).unwrap();
    test.run(&["check", "--add-noqa", "a.do", "c.do"], b"", 0);
    fs::set_permissions(&path, permissions).unwrap();
    assert_eq!(
        fs::read_to_string(test.0.join("a.do")).unwrap(),
        "sum x  // noqa: ABR001\n"
    );
}

#[test]
fn listings_retain_valid_inputs() {
    let test = CliTest::new();
    test.write("b.do", "sum x\n");
    test.write("a.do", "sum y\n");
    for flag in ["--show-files", "--show-settings"] {
        let listing = |args: &[&str]| {
            test.run(&[&["check", flag][..], args].concat(), b"", 0)
                .stdout
        };
        let expected = listing(&["b.do", "a.do"]);
        assert_ne!(expected, b"");
        assert_eq!(listing(&["absent.do", "b.do", "a.do"]), expected);
    }
}

#[cfg(unix)]
#[test]
fn stdin_aliases_and_settings_use_target_restrictions() {
    use std::os::unix::fs::symlink;
    let test = CliTest::new();
    let input = b"gen x=1+2\n";
    test.write("stuff.toml", "indent-width=2\n");
    test.write("target/a.do", input);
    test.write(
        "target/stuff.toml",
        "[lint]\nunfixable=['ABR001']\n[format]\nexclude=['a.do']\n",
    );
    symlink("target/a.do", test.0.join("alias.do")).unwrap();
    symlink("target", test.0.join("linked")).unwrap();
    for path in ["alias.do", "linked/a.do"] {
        let lint = test.run(&["check", "--fix", "--stdin-filename", path, "-"], input, 1);
        assert_eq!(lint.stdout, input);
        let format = test.run(&["format", "--stdin-filename", path, "-"], input, 0);
        assert_eq!(format.stdout, input);
        let report = test.run(&["check", "--show-settings", path], b"", 0);
        let settings = String::from_utf8(report.stdout).unwrap();
        assert!(
            settings.contains("ABR001 = abbreviated-command (fixable = false)"),
            "{settings}"
        );
        assert!(settings.contains("target/stuff.toml"));
        assert!(settings.contains("formatter.excluded = true"));
    }
    let report = test.run(
        &["check", "--show-settings", "target/a.do", "alias.do"],
        b"",
        0,
    );
    let settings = String::from_utf8(report.stdout).unwrap();
    assert_eq!(settings.matches("target/a.do").count(), 1);
    let lint = test.run(
        &["check", "--fix", "--stdin-filename", "virtual.do", "-"],
        input,
        0,
    );
    assert_eq!(lint.stdout, b"generate x=1+2\n");
    let format = test.run(&["format", "--stdin-filename", "virtual.do", "-"], input, 0);
    assert_eq!(format.stdout, b"gen x = 1 + 2\n");
    assert_eq!(fs::read(test.0.join("target/a.do")).unwrap(), input);
}

#[cfg(unix)]
#[test]
fn unconfigured_symlink_targets_use_defaults_in_any_working_directory() {
    use std::os::unix::fs::symlink;
    let real = CliTest::new();
    let view = CliTest::new();
    let work = CliTest::new();
    let input = b"gen x=1\n";
    real.write("a.do", input);
    view.write(
        "stuff.toml",
        "exclude=['*.do']\n[lint]\nexclude=['*.do']\n[format]\nexclude=['*.do']\n",
    );
    work.write(
        "stuff.toml",
        "[lint]\nignore=['ABR001']\n[format]\nexclude=['*.do']\n",
    );
    let link = view.0.join("link.do");
    symlink(real.0.join("a.do"), &link).unwrap();
    let absolute = link.to_str().unwrap();
    for (cwd, path) in [(&real, absolute), (&view, "link.do"), (&work, absolute)] {
        cwd.run(&["check", "-n", path], b"", 1);
        cwd.run(&["format", "-n", "--check", path], b"", 1);
        let check = cwd.run(&["check", "--fix", "--stdin-filename", path, "-"], input, 0);
        assert_eq!(check.stdout, b"generate x=1\n");
        let format = cwd.run(&["format", "--stdin-filename", path, "-"], input, 0);
        assert_eq!(format.stdout, b"gen x = 1\n");
    }

    // Both fixed settings and CLI overrides still apply to the target.
    for (flag, value) in [("--config", "stuff.toml"), ("--exclude", "a.do")] {
        view.run(&["check", flag, value, "link.do"], b"", 0);
        let format = view.run(
            &["format", flag, value, "--stdin-filename", "link.do", "-"],
            input,
            0,
        );
        assert_eq!(format.stdout, input);
    }
    assert_eq!(fs::read(real.0.join("a.do")).unwrap(), input);
}
