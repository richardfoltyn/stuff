use std::process::Command;

mod format;
mod lint;
mod ssc;
mod version;

fn command() -> Command {
    Command::new(env!("CARGO_BIN_EXE_stuff"))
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
fn unsupported_option() -> anyhow::Result<()> {
    let output = command().args(["check", "--unsupported"]).output()?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout, b"");
    assert!(String::from_utf8(output.stderr)?.contains("--unsupported"));
    Ok(())
}

struct CliTest(std::path::PathBuf);

impl CliTest {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("stuff-cli-{}-{id}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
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
        child.stdin.take().unwrap().write_all(input).unwrap();
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(status), "{args:?}: {output:?}");
        output
    }
}

impl Drop for CliTest {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}
