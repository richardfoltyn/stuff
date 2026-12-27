use std::process::Command;

mod lint;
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
    let output = command().args(["check", "--fix"]).output()?;
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout, b"");
    assert!(String::from_utf8(output.stderr)?.contains("--fix"));
    Ok(())
}
