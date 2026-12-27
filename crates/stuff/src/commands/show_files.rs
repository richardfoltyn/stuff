use crate::args::ConfigArguments;
use anyhow::Result;
use std::io::Write;
use stuff_workspace::resolver::ProjectFiles;

pub(crate) fn show_files(
    project: ProjectFiles<'_>,
    config: &ConfigArguments,
    writer: &mut dyn Write,
) -> Result<()> {
    let (paths, _) = project.into_files()?;
    config.report_discovery(paths.len());
    for file in paths {
        writeln!(writer, "{}", file.path().display())?;
    }
    Ok(())
}
