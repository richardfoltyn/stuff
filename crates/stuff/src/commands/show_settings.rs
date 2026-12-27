use anyhow::{Context, Result};
use std::io::Write;
use stuff_workspace::resolver::{ProjectFiles, ResolvedFile};

pub(crate) fn show_settings(project: ProjectFiles<'_>, writer: &mut dyn Write) -> Result<()> {
    let (paths, resolver) = project.into_files()?;
    let file = paths.first().context("No Stata files found")?;
    let path = file.path();
    let project = resolver.resolve_with_path(path);
    writeln!(writer, "Resolved settings for: \"{}\"", path.display())?;
    if let Some(config) = project.config_path() {
        writeln!(writer, "Settings path: \"{}\"", config.display())?;
    }
    if let ResolvedFile::Alias { .. } = file {
        for name in file.other_paths() {
            let origin = resolver.resolve_with_path(name);
            writeln!(
                writer,
                "Also applying restrictions for: \"{}\"",
                name.display()
            )?;
            if let Some(config) = origin.config_path() {
                writeln!(writer, "Settings path: \"{}\"", config.display())?;
            }
        }
        let mut settings = project.settings.clone();
        settings.linter = file.linter_settings(&resolver).into_owned();
        settings.linter.rules = settings.linter.rules_for_path(path);
        writeln!(writer, "Effective settings:")?;
        write!(writer, "{settings}")?;
        writeln!(
            writer,
            "linter.excluded = {}",
            file.excluded_for(&resolver, |s| &s.linter.exclude)
        )?;
        writeln!(
            writer,
            "formatter.excluded = {}",
            file.excluded_for(&resolver, |s| &s.formatter.exclude)
        )?;
    } else {
        write!(writer, "{}", project.settings)?;
    }
    Ok(())
}
