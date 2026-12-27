use crate::{
    ExitStatus,
    args::{ConfigArguments, FormatArguments},
    fs::{diff, relativize_path, write_if_unchanged},
};
use anyhow::{Context, Result};
use rayon::prelude::*;
use ruff_source_file::LineIndex;
use std::{
    io::{self, Write},
    path::Path,
};
use stuff_stata_formatter::format_module_source;
use stuff_workspace::{
    FormatterSettings,
    resolver::{RootProject, project_files_in_path},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FormatMode {
    Write,
    Check,
    Diff,
}

impl FormatMode {
    pub(crate) fn from_cli(cli: &FormatArguments) -> Self {
        if cli.diff {
            Self::Diff
        } else if cli.check {
            Self::Check
        } else {
            Self::Write
        }
    }

    pub(crate) fn status(self, changed: bool, cli: &FormatArguments) -> ExitStatus {
        if changed && (self != Self::Write || cli.exit_non_zero_on_format) {
            ExitStatus::Failure
        } else {
            ExitStatus::Success
        }
    }
}

pub(crate) fn format_source(
    source: &str,
    path: Option<&Path>,
    settings: &FormatterSettings,
) -> Result<String> {
    let printed = format_module_source(source, settings.options.clone()).map_err(|error| {
        let name = path.map_or_else(|| "-".to_owned(), relativize_path);
        if let Some(range) = error.range() {
            let at = LineIndex::from_source_text(source).line_column(range.start(), source);
            anyhow::anyhow!("Failed to parse {name}:{}:{}: {error}", at.line, at.column)
        } else {
            anyhow::anyhow!("Failed to format {name}: {error}")
        }
    })?;
    Ok(printed.into_code())
}

enum FormatResult {
    Unchanged,
    Formatted,
    Diff(String),
}

fn format_path(
    path: &Path,
    settings: &FormatterSettings,
    mode: FormatMode,
) -> Result<FormatResult> {
    let source = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    let formatted = format_source(&source, Some(path), settings)?;
    if source == formatted {
        return Ok(FormatResult::Unchanged);
    }
    match mode {
        FormatMode::Write => write_if_unchanged(path, &source, &formatted)?,
        FormatMode::Check => {}
        FormatMode::Diff => return Ok(FormatResult::Diff(diff(&source, &formatted, Some(path)))),
    }
    Ok(FormatResult::Formatted)
}

pub(crate) fn format(
    cli: &FormatArguments,
    config: &ConfigArguments,
    root: &RootProject,
) -> Result<ExitStatus> {
    let mode = FormatMode::from_cli(cli);
    let (mut files, resolver) = project_files_in_path(&cli.files, root, config)?;
    files.retain(|file| {
        let settings = resolver.resolve(file.path());
        !file.excluded(settings, &settings.formatter.exclude)
    });
    let results: Vec<_> = files
        .par_iter()
        .map(|file| {
            let path = file.path();
            format_path(path, &resolver.resolve(path).formatter, mode)
        })
        .collect();
    let (mut changed, mut unchanged, mut failed) = (0, 0, false);
    let mut stdout = io::stdout().lock();
    for (file, result) in files.iter().zip(results) {
        match result {
            Ok(FormatResult::Unchanged) => unchanged += 1,
            Ok(result) => {
                changed += 1;
                if let FormatResult::Diff(diff) = result {
                    write!(stdout, "{diff}")?;
                } else if mode == FormatMode::Check {
                    writeln!(stdout, "Would reformat: {}", relativize_path(file.path()))?;
                }
            }
            Err(err) => {
                eprintln!("error: {err:#}");
                failed = true;
            }
        }
    }
    if !config.quiet && changed + unchanged > 0 {
        let mut summary = Vec::new();
        let write = mode == FormatMode::Write;
        for (count, label) in [
            (
                changed,
                if write {
                    "reformatted"
                } else {
                    "would be reformatted"
                },
            ),
            (
                unchanged,
                if write {
                    "left unchanged"
                } else {
                    "already formatted"
                },
            ),
        ] {
            if count > 0 {
                let plural = if count == 1 { "" } else { "s" };
                summary.push(format!("{count} file{plural} {label}"));
            }
        }
        let line = summary.join(", ");
        if mode == FormatMode::Diff {
            eprintln!("{line}");
        } else {
            writeln!(stdout, "{line}")?;
        }
    }
    Ok(if failed {
        ExitStatus::Error
    } else {
        mode.status(changed > 0, cli)
    })
}
