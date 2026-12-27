use crate::args::ConfigArguments;
use anyhow::{Context, Result};
use std::{io::Write, path::PathBuf};
use stuff_workspace::resolver::{RootProject, project_files_in_path};

pub(crate) fn show_settings(
    files: &[PathBuf],
    root: &RootProject,
    config: &ConfigArguments,
    writer: &mut impl Write,
) -> Result<()> {
    let (paths, resolver) = project_files_in_path(files, root, config)?;
    let path = paths.first().context("No Stata files found")?.path();
    let project = resolver.resolve_with_path(path);
    writeln!(writer, "Resolved settings for: \"{}\"", path.display())?;
    if let Some(config) = project.config_path() {
        writeln!(writer, "Settings path: \"{}\"", config.display())?;
    }
    write!(writer, "{}", project.settings)?;
    Ok(())
}
