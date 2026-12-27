use crate::command;

#[test]
fn version_basics() -> anyhow::Result<()> {
    for arg in ["version", "--version"] {
        let output = command().arg(arg).output()?;
        assert!(output.status.success());
        assert_eq!(output.stderr, b"");
        assert_eq!(
            String::from_utf8(output.stdout)?,
            concat!("stuff ", env!("CARGO_PKG_VERSION"), "\n")
        );
    }
    Ok(())
}

#[test]
fn version_json() -> anyhow::Result<()> {
    let output = command()
        .args(["version", "--output-format", "json"])
        .output()?;
    assert!(output.status.success());
    assert_eq!(output.stderr, b"");
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&output.stdout)?,
        serde_json::json!({"version": env!("CARGO_PKG_VERSION"), "commit_info": null})
    );
    Ok(())
}
