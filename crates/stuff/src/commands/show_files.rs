use crate::args::ConfigArguments;
use anyhow::Result;
use std::{io::Write, path::PathBuf};
use stuff_workspace::resolver::{RootProject, project_files_in_path};

pub(crate) fn show_files(
    files: &[PathBuf],
    root: &RootProject,
    config: &ConfigArguments,
    writer: &mut impl Write,
) -> Result<()> {
    let (paths, _) = project_files_in_path(files, root, config)?;
    config.report_discovery(paths.len());
    for file in paths {
        writeln!(writer, "{}", file.path().display())?;
    }
    Ok(())
}
