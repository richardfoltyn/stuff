use anyhow::{Context, Result};
use std::io::Write;
use stuff_workspace::resolver::ProjectFiles;

pub(crate) fn show_settings(project: ProjectFiles<'_>, writer: &mut dyn Write) -> Result<()> {
    let (paths, resolver) = project.into_files()?;
    let path = paths.first().context("No Stata files found")?.path();
    let project = resolver.resolve_with_path(path);
    writeln!(writer, "Resolved settings for: \"{}\"", path.display())?;
    if let Some(config) = project.config_path() {
        writeln!(writer, "Settings path: \"{}\"", config.display())?;
    }
    write!(writer, "{}", project.settings)?;
    Ok(())
}
