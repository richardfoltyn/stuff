use std::process::Command;

mod cache;
#[path = "../common/mod.rs"]
mod common;
#[path = "../ssc/corpus.rs"]
mod corpus;
mod format;
mod lint;
mod server;
mod skills;
mod ssc;
mod version;

fn command() -> Command {
    // Reuse the CLI and LSP tests against the executable extracted from a release archive.
    if let Some(binary) = std::env::var_os("STUFF_TEST_BINARY") {
        assert!(std::path::Path::new(&binary).is_absolute());
        let mut cmd = Command::new(binary);
        cmd.env_clear();
        #[cfg(windows)]
        cmd.env("SystemRoot", std::env::var_os("SystemRoot").unwrap());
        return cmd;
    }

    let mut cmd = common::stuff_command();
    for key in [
        "STUFF_CACHE_DIR",
        "STUFF_NO_CACHE",
        "STUFF_OUTPUT_FORMAT",
        "STUFF_OUTPUT_FILE",
        "FORCE_COLOR",
        "CLICOLOR_FORCE",
        "NO_COLOR",
    ] {
        cmd.env_remove(key);
    }
    cmd
}

#[test]
fn help() -> anyhow::Result<()> {
    for subcommand in ["check", "format"] {
        let output = command().args(["help", subcommand]).output()?;
        assert!(output.status.success());
        assert_eq!(output.stderr, b"");
        assert!(String::from_utf8(output.stdout)?.contains("[FILES]..."));
    }
    Ok(())
}

#[test]
fn unsupported_option_exits_before_reading_stdin() {
    // Exceed the pipe capacity so the write cannot finish before argument parsing.
    let input = vec![b'x'; 2 * 1024 * 1024];
    let output = CliTest::new().run(&["check", "--unsupported", "-"], &input, 2);
    assert_eq!(output.stdout, b"");
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("--unsupported")
    );
}

struct CliTest(std::path::PathBuf);

impl CliTest {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("stuff-cli-{}-{id}", std::process::id()));
        std::fs::create_dir(&path).unwrap();

        // Resolve macOS temp directory symlinks and Windows short names before
        // launching the CLI. Keep ordinary Windows paths free of verbatim prefixes.
        let path = path.canonicalize().unwrap();
        Self(dunce::simplified(&path).to_path_buf())
    }

    fn write(&self, file: &str, source: impl AsRef<[u8]>) {
        let path = self.0.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }

    fn run(&self, args: &[&str], input: &[u8], status: i32) -> std::process::Output {
        use std::{io::Write, process::Stdio};
        let mut child = command()
            .args(args)
            .current_dir(&self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let written = child.stdin.take().unwrap().write_all(input);
        let output = child.wait_with_output().unwrap();
        // The CLI can reject arguments or finish a file-only command before reading stdin.
        if let Err(error) = written {
            assert_eq!(
                error.kind(),
                std::io::ErrorKind::BrokenPipe,
                "{args:?}: {error}"
            );
        }
        assert_eq!(output.status.code(), Some(status), "{args:?}: {output:?}");
        output
    }
}

impl Drop for CliTest {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn rule_and_settings_metadata() {
    let test = CliTest::new();
    let json = |args: &[&str]| {
        serde_json::from_slice::<serde_json::Value>(&test.run(args, b"", 0).stdout).unwrap()
    };
    let families = json(&["linter", "--output-format=json"]);
    let rules = json(&["rule", "--all", "--output-format=json"]);
    assert_eq!(rules.as_array().unwrap().len(), 4);
    for rule in rules.as_array().unwrap() {
        let code = rule["code"].as_str().unwrap();
        assert_eq!(&json(&["rule", code, "--output-format=json"]), rule);
        assert!(
            families
                .as_array()
                .unwrap()
                .iter()
                .any(|family| family["name"] == rule["linter"]
                    && code.starts_with(family["prefix"].as_str().unwrap()))
        );
        let output = test.run(&["rule", code], b"", 0);
        assert!(
            String::from_utf8(output.stdout)
                .unwrap()
                .contains(rule["name"].as_str().unwrap())
        );
    }
    test.run(&["rule"], b"", 2);
    test.run(&["rule", "--all", "C001"], b"", 2);
    test.run(&["rule", "ABR"], b"", 2);
    let options = json(&["config", "--output-format=json"]);
    assert_eq!(options["line-length"]["default"], "88");
    assert_eq!(
        options["format.indent-style"],
        json(&["config", "format", "--output-format=json"])["indent-style"]
    );
    for (name, field) in options.as_object().unwrap() {
        assert_eq!(field, &json(&["config", name, "--output-format=json"]));
        let example = field["example"].as_str().unwrap();
        let value = if let Some((group, _)) = name.split_once('.') {
            format!("{group}.{example}")
        } else {
            example.to_owned()
        };
        let result = toml::from_str::<stuff_workspace::options::Options>(&value);
        assert!(result.is_ok(), "{name}: {result:?}");
    }
    test.run(&["config", "format.unknown"], b"", 2);
    test.run(&["version", "--config", "bad=true"], b"", 2);
}

#[test]
fn silent_suppresses_diffs_and_statistics() {
    let test = CliTest::new();
    let source = b"gen x=1\n";
    test.write("data.do", source);
    for args in [
        &["check", "-s", "--diff", "data.do"][..],
        &["check", "-s", "--diff", "-"],
        &["check", "-s", "--statistics", "data.do"],
        &[
            "check",
            "--silent",
            "--statistics",
            "--output-format=json",
            "-",
        ],
        &["format", "-s", "--diff", "data.do"],
        &["format", "-s", "--diff", "-"],
    ] {
        let output = test.run(args, source, 1);
        assert_eq!(output.stdout, b"", "{args:?}");
        assert_eq!(output.stderr, b"", "{args:?}");
    }
    test.run(
        &[
            "check",
            "-s",
            "--statistics",
            "--output-format=json-lines",
            "-",
        ],
        source,
        2,
    );
    assert_eq!(
        test.run(&["format", "-s", "-"], source, 0).stdout,
        b"gen x = 1\n"
    );
}

#[test]
fn unsupported_and_conflicting_flags() {
    let test = CliTest::new();
    for args in [
        &["check", "--watch"][..],
        &["check", "--preview"],
        &["format", "--range=1-2"],
        &["check", "--add-ignore"],
        &["format", "--output-format=sarif"],
        &["check", "--statistics", "--diff"],
        &["check", "--show-files", "--ignore-noqa"],
        &["check", "--show-settings", "--stdin-filename=x.do"],
        &["check", "--add-noqa", "--fix"],
        &["check", "--add-noqa", "-"],
        &["-q", "-s", "check"],
        &["format", "--color=maybe"],
    ] {
        test.run(args, b"", 2);
    }
}
