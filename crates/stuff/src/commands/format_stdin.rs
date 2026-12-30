use super::format::{FormatMode, format_source};
use crate::{
    ExitStatus,
    args::{ConfigArguments, FormatArguments},
    fs::diff,
    printer::write_diff,
    stdin::{discovery_root, parrot_stdin, read_from_stdin, resolve_stdin},
};
use anyhow::Result;
use std::io::{self, Write};
use stuff_linter::logging::LogLevel;
use stuff_workspace::resolver::{Resolver, RootProject};

pub(crate) fn format_stdin(
    cli: &FormatArguments,
    config: &ConfigArguments,
    root: &RootProject,
) -> Result<ExitStatus> {
    let mode = FormatMode::from_cli(cli);
    let path = cli.stdin_filename.as_deref();
    let fallback = discovery_root(path, root, config)?;
    let mut resolver = Resolver::new(fallback.as_ref().unwrap_or(root));
    let Some(file) = resolve_stdin(path, &mut resolver, config, |s| &s.formatter.exclude)? else {
        if mode == FormatMode::Write {
            parrot_stdin()?;
        }
        return Ok(ExitStatus::Success);
    };
    let settings = &resolver.resolve(file.path()).formatter;
    let path = path.map(|_| file.path());
    let source = match read_from_stdin().and_then(|bytes| {
        String::from_utf8(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }) {
        Ok(source) => source,
        Err(error) => {
            config.log_error(error);
            return Ok(ExitStatus::Error);
        }
    };
    let formatted = match format_source(&source, path, settings) {
        Ok(code) => code,
        Err(err) => {
            config.log_error(format_args!("{err:#}"));
            return Ok(ExitStatus::Error);
        }
    };
    let changed = formatted != source;
    match mode {
        FormatMode::Write => io::stdout().lock().write_all(formatted.as_bytes())?,
        FormatMode::Diff if changed && config.log_level > LogLevel::Silent => {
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
