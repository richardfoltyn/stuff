use crate::{
    args::{SkillAgent, SkillsInstallCommand},
    fs::write_if_unchanged,
};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use stuff_linter::logging::LogLevel;

const SKILL: &str = include_str!("../../../../.agents/skills/stuff-formatter/SKILL.md");

pub(crate) fn get() -> Result<()> {
    io::stdout().lock().write_all(SKILL.as_bytes())?;
    Ok(())
}

pub(crate) fn install(args: SkillsInstallCommand, level: LogLevel) -> Result<()> {
    let root = if let Some(path) = args.path {
        path
    } else {
        let base = if args.global {
            std::env::home_dir()
                .filter(|home| home.is_absolute())
                .context("Cannot determine the home directory for --global")?
        } else {
            PathBuf::new()
        };
        let agent = match args.agent {
            Some(SkillAgent::Claude) => ".claude",
            _ => ".agents",
        };
        base.join(agent).join("skills")
    };
    let dir = root.join("stuff-formatter");
    let path = dir.join("SKILL.md");
    fs::create_dir_all(&dir).with_context(|| format!("Failed to create {}", dir.display()))?;
    let status = write_skill(&path, args.force)
        .with_context(|| format!("Failed to install {}", path.display()))?;
    if level >= LogLevel::Default {
        writeln!(io::stderr().lock(), "{status} {}", path.display())?;
    }
    Ok(())
}

fn write_skill(path: &Path, force: bool) -> Result<&'static str> {
    match fs::File::create_new(path) {
        Ok(mut file) => {
            file.write_all(SKILL.as_bytes())?;
            Ok("Installed")
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            ensure!(
                fs::symlink_metadata(path)?.is_file(),
                "Expected a regular file"
            );
            let original = fs::read(path)?;
            if original == SKILL.as_bytes() {
                return Ok("Already installed");
            }
            ensure!(
                force,
                "SKILL.md differs from the bundled skill. Use --force to replace it."
            );
            write_if_unchanged(path, original, SKILL)?;
            Ok("Updated")
        }
        Err(error) => Err(error.into()),
    }
}
