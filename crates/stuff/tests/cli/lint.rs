use super::command;
use std::fs;

#[test]
fn check_explicit_files() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(format!("stuff-check-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let path = dir.join("sample.do");
    let check = || command().arg("check").arg(&path).output();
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
