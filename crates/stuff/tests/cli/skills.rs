use crate::{CliTest, command};
use std::fs;

const SKILL: &[u8] = include_bytes!("../../../../.agents/skills/stuff-formatter/SKILL.md");

#[test]
fn get_bundled_skill() -> anyhow::Result<()> {
    let test = CliTest::new();
    let help = test.run(&["--help"], b"", 0);
    assert!(String::from_utf8(help.stdout)?.contains("skills"));
    let output = test.run(&["skills", "get"], b"", 0);
    assert_eq!(output.stdout, SKILL);
    assert_eq!(output.stderr, b"");
    assert!(fs::read_dir(&test.0)?.next().is_none());
    Ok(())
}

#[test]
fn install_for_each_agent_and_scope() -> anyhow::Result<()> {
    for (agent, dir) in [
        (None, ".agents"),
        (Some("claude"), ".claude"),
        (Some("codex"), ".agents"),
        (Some("agy"), ".agents"),
        (Some("opencode"), ".agents"),
        (Some("pi"), ".agents"),
    ] {
        for global in [false, true] {
            let project = CliTest::new();
            let home = CliTest::new();
            let mut cmd = command();
            cmd.current_dir(&project.0)
                .env("HOME", &home.0)
                .env("USERPROFILE", &home.0)
                .args(["skills", "install"]);
            if let Some(agent) = agent {
                cmd.args(["--agent", agent]);
            }
            if global {
                cmd.arg("--global");
            }
            let output = cmd.output()?;
            assert!(output.status.success(), "{cmd:?}: {output:?}");
            assert_eq!(output.stdout, b"");
            let (target, other) = if global {
                (home, project)
            } else {
                (project, home)
            };
            let path = target.0.join(dir).join("skills/stuff-formatter/SKILL.md");
            assert_eq!(fs::read(path)?, SKILL);
            assert!(fs::read_dir(&other.0)?.next().is_none());
        }
    }
    Ok(())
}

#[test]
fn custom_path_and_overwrite_protection() -> anyhow::Result<()> {
    let test = CliTest::new();
    let mut args = vec!["skills", "install", "--path", "custom skills"];
    let path = test.0.join("custom skills/stuff-formatter/SKILL.md");
    test.run(&args, b"", 0);
    assert_eq!(fs::read(&path)?, SKILL);

    fs::File::options()
        .write(true)
        .open(&path)?
        .set_modified(std::time::UNIX_EPOCH)?;
    let modified = path.metadata()?.modified()?;
    test.run(&args, b"", 0);
    assert_eq!(path.metadata()?.modified()?, modified);

    fs::write(&path, "local edits")?;
    let output = test.run(&args, b"", 2);
    assert!(String::from_utf8(output.stderr)?.contains("--force"));
    assert_eq!(fs::read_to_string(&path)?, "local edits");
    args.push("--force");
    test.run(&args, b"", 0);
    assert_eq!(fs::read(&path)?, SKILL);
    assert!(!test.0.join(".agents").exists());
    Ok(())
}

#[test]
fn conflicting_destinations() -> anyhow::Result<()> {
    let test = CliTest::new();
    for option in ["--global", "--agent=claude"] {
        test.run(&["skills", "install", "--path", "custom", option], b"", 2);
    }
    assert!(fs::read_dir(&test.0)?.next().is_none());
    Ok(())
}

#[cfg(unix)]
#[test]
fn force_preserves_symlink_and_target() -> anyhow::Result<()> {
    let test = CliTest::new();
    let dir = test.0.join(".agents/skills/stuff-formatter");
    fs::create_dir_all(&dir)?;
    let target = test.0.join("local.md");
    fs::write(&target, "local edits")?;
    let path = dir.join("SKILL.md");
    std::os::unix::fs::symlink(&target, &path)?;
    test.run(&["skills", "install", "--force"], b"", 2);
    assert!(path.is_symlink());
    assert_eq!(fs::read_to_string(&target)?, "local edits");
    Ok(())
}

#[test]
fn review_preview_and_apply_with_fixes_enabled() -> anyhow::Result<()> {
    let test = CliTest::new();
    test.write(
        "stuff.toml",
        "fix = true\nfix-only = true\nunsafe-fixes = true\n",
    );
    let source = b"gen x=1\n";
    test.write("analysis.do", source);
    let path = test.0.join("analysis.do");
    let check = [
        "check",
        "--no-fix",
        "--no-fix-only",
        "--output-format",
        "json",
        "analysis.do",
    ];
    let format = ["format", "--check", "analysis.do"];
    let output = test.run(&check, b"", 1);
    let diagnostics: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(diagnostics[0]["code"], "ABR001");
    test.run(&format, b"", 1);
    test.run(
        &["check", "--diff", "--no-unsafe-fixes", "analysis.do"],
        b"",
        1,
    );
    test.run(&["format", "--diff", "analysis.do"], b"", 1);
    assert_eq!(fs::read(&path)?, source);

    test.run(
        &["check", "--fix", "--no-unsafe-fixes", "analysis.do"],
        b"",
        0,
    );
    test.run(&["format", "analysis.do"], b"", 0);
    assert_eq!(fs::read(&path)?, b"generate x = 1\n");
    test.run(&check, b"", 0);
    test.run(&format, b"", 0);
    Ok(())
}
