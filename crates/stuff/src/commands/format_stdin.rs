use super::format::{FormatMode, format_source};
use crate::{
    ExitStatus,
    args::{ConfigArguments, FormatArguments},
    fs::diff,
    printer::write_diff,
    stdin::{excluded, parrot_stdin, read_from_stdin},
};
use anyhow::Result;
use std::io::{self, Write};
use stuff_workspace::resolver::RootProject;

pub(crate) fn format_stdin(
    cli: &FormatArguments,
    config: &ConfigArguments,
    root: &RootProject,
) -> Result<ExitStatus> {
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
    let formatted = match format_source(&source, path, settings) {
        Ok(code) => code,
        Err(err) => {
            if config.log_level > stuff_linter::logging::LogLevel::Silent {
                eprintln!("error: {err:#}");
            }
            return Ok(ExitStatus::Error);
        }
    };
    let changed = formatted != source;
    match mode {
        FormatMode::Write => io::stdout().lock().write_all(formatted.as_bytes())?,
        FormatMode::Diff if changed => {
            write_diff(
                &mut io::stdout().lock(),
                &diff(&source, &formatted, path),
                config.color,
            )?;
        }
        _ => {}
    }
    // A successful stdin write always returns the formatted stream with status 0.
    Ok(match mode {
        FormatMode::Write => ExitStatus::Success,
        FormatMode::Check | FormatMode::Diff => mode.status(changed, cli),
    })
}
