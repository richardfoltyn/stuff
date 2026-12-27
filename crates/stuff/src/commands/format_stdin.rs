use super::format::{FormatMode, format_source};
use crate::{
    ExitStatus,
    args::FormatArguments,
    fs::diff,
    stdin::{excluded, parrot_stdin, read_from_stdin},
};
use anyhow::Result;
use std::io::{self, Write};
use stuff_workspace::resolver::RootProject;

pub(crate) fn format_stdin(cli: &FormatArguments, root: &RootProject) -> Result<ExitStatus> {
    let mode = FormatMode::from_cli(cli);
    let settings = &root.project.settings.formatter;
    let path = cli.stdin_filename.as_deref();
    if excluded(path, root, &settings.exclude) {
        if mode == FormatMode::Write {
            parrot_stdin()?;
        }
        return Ok(ExitStatus::Success);
    }
    let source = String::from_utf8(read_from_stdin()?)?;
    let formatted = format_source(&source, path, settings)?;
    let changed = formatted != source;
    match mode {
        FormatMode::Write => io::stdout().lock().write_all(formatted.as_bytes())?,
        FormatMode::Diff if changed => {
            write!(io::stdout().lock(), "{}", diff(&source, &formatted, path))?;
        }
        _ => {}
    }
    // A successful stdin write always returns the formatted stream with status 0.
    Ok(match mode {
        FormatMode::Write => ExitStatus::Success,
        FormatMode::Check | FormatMode::Diff => mode.status(changed, cli),
    })
}
