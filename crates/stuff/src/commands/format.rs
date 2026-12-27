use crate::{
    ExitStatus,
    args::{ConfigArguments, FormatArguments},
    cache::{Cache, FileCacheKey, PackageCacheMap},
    fs::{diff, relativize_path, write_if_unchanged},
    printer::{Emitter, Report, emit},
};
use anyhow::{Context, Result};
use rayon::prelude::*;
use ruff_diagnostics::{Edit, Fix};
use ruff_source_file::LineIndex;
use ruff_text_size::{TextLen, TextRange, TextSize};
use std::{
    io::{self, Write},
    path::Path,
};
use stuff_linter::logging::LogLevel;
use stuff_stata_formatter::{FormatModuleError, format_module_source};
use stuff_workspace::{
    FormatterSettings,
    resolver::{ProjectFiles, ResolvedFile, RootProject, project_files_in_path},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
            anyhow::Error::new(error)
                .context(format!("Failed to parse {name}:{}:{}", at.line, at.column))
        } else {
            anyhow::Error::new(error).context(format!("Failed to format {name}"))
        }
    })?;
    Ok(printed.into_code())
}

enum FormatResult {
    Unchanged,
    Formatted,
    Diff {
        unformatted: String,
        formatted: String,
    },
    Error {
        source: String,
        range: TextRange,
        message: String,
    },
    Io(String),
    InvalidOutput(String),
}

fn format_path(
    file: &ResolvedFile,
    cache: Option<&Cache>,
    settings: &FormatterSettings,
    mode: FormatMode,
) -> Result<FormatResult> {
    let path = file.path();
    let bytes = match std::fs::read(file.target()) {
        Ok(bytes) => bytes,
        Err(err) => return Ok(FormatResult::Io(err.to_string())),
    };
    let key = |content: &[u8]| {
        let cache = cache?;
        let key = FileCacheKey::new(file, content, ("format", mode), ())?;
        Some((cache, key))
    };
    let before = key(&bytes);
    if let Some((cache, key)) = before
        && cache.get(key)
    {
        return Ok(FormatResult::Unchanged);
    }
    let source = match String::from_utf8(bytes) {
        Ok(source) => source,
        Err(err) if mode == FormatMode::Check => {
            let valid = err.utf8_error().valid_up_to();
            return Ok(FormatResult::Error {
                source: std::str::from_utf8(&err.as_bytes()[..valid])?.to_owned(),
                range: TextRange::empty(valid.try_into()?),
                message: "Invalid UTF-8".into(),
            });
        }
        Err(err) => return Err(err).with_context(|| format!("Failed to read {}", path.display())),
    };
    let formatted = match format_source(&source, Some(path), settings) {
        Ok(code) => code,
        Err(error) => {
            if mode == FormatMode::Check
                && let Some(err) = error.downcast_ref::<FormatModuleError>()
            {
                let Some(range) = err.range() else {
                    return Ok(FormatResult::InvalidOutput(err.to_string()));
                };
                return Ok(FormatResult::Error {
                    source,
                    range,
                    message: err.to_string(),
                });
            }
            return Err(error);
        }
    };
    if source == formatted {
        if let Some((cache, key)) = before {
            cache.update(key);
        }
        return Ok(FormatResult::Unchanged);
    }
    match mode {
        FormatMode::Write => {
            write_if_unchanged(file.target(), &source, &formatted)?;
            if let Some((cache, key)) = key(formatted.as_bytes()) {
                cache.update(key);
            }
        }
        FormatMode::Check | FormatMode::Diff => {
            return Ok(FormatResult::Diff {
                unformatted: source,
                formatted,
            });
        }
    }
    Ok(FormatResult::Formatted)
}

// As in Ruff's ModifiedRange, trim equal Unicode scalars at both ends.
// The suffix must never extend back into the shared prefix.
fn modified_range(before: &str, after: &str) -> (TextRange, TextRange) {
    let common = |left: &mut dyn Iterator<Item = char>, right: &mut dyn Iterator<Item = char>| {
        left.zip(right)
            .take_while(|(a, b)| a == b)
            .fold(TextSize::default(), |n, (c, _)| n + c.text_len())
    };
    let start = common(&mut before.chars(), &mut after.chars());
    let suffix = common(
        &mut before[start.to_usize()..].chars().rev(),
        &mut after[start.to_usize()..].chars().rev(),
    );
    (
        TextRange::new(start, before.text_len() - suffix),
        TextRange::new(start, after.text_len() - suffix),
    )
}

fn write_changed(emitter: &mut Emitter, path: &Path, result: &FormatResult) -> Result<()> {
    let fix;
    let io_message;
    let (source, range, code, message, edit, formatted) = match result {
        FormatResult::Diff {
            unformatted,
            formatted,
        } => {
            let (old, new) = modified_range(unformatted, formatted);
            fix = emitter.machine_readable().then(|| {
                let edit = if new.is_empty() {
                    Edit::range_deletion(old)
                } else {
                    Edit::range_replacement(formatted[new].to_owned(), old)
                };
                Fix::safe_edit(edit)
            });
            (
                unformatted.as_str(),
                old,
                "unformatted",
                "File would be reformatted",
                fix.as_ref(),
                Some(formatted.as_str()),
            )
        }
        FormatResult::Error {
            source,
            range,
            message,
        } => (
            source.as_str(),
            *range,
            "invalid-syntax",
            message.as_str(),
            None,
            None,
        ),
        FormatResult::InvalidOutput(message) => (
            "",
            TextRange::default(),
            "format-error",
            message.as_str(),
            None,
            None,
        ),
        FormatResult::Io(error) => {
            io_message = format!("{}: {error}", path.display());
            (
                "",
                TextRange::default(),
                "io",
                io_message.as_str(),
                None,
                None,
            )
        }
        _ => return Ok(()),
    };
    let index = LineIndex::from_source_text(source);
    emitter.write(
        &Report {
            path,
            source,
            index: &index,
            range,
            code,
            name: code,
            has_source: !matches!(result, FormatResult::Io(_) | FormatResult::InvalidOutput(_)),
            message,
            fix: edit,
            help: None,
            formatted,
        },
        false,
    )
}

fn write_checks(
    results: &[(&Path, Result<FormatResult>)],
    format: stuff_linter::settings::types::OutputFormat,
    color: bool,
    writer: &mut dyn Write,
) -> Result<()> {
    let mut buffer = io::BufWriter::new(writer);
    emit(format, color, &mut buffer, |emitter| {
        for (path, result) in results {
            if let Ok(result) = result {
                write_changed(emitter, path, result)?;
            }
        }
        Ok(())
    })?;
    buffer.flush()?;
    Ok(())
}

pub(crate) fn format(
    cli: &FormatArguments,
    config: &ConfigArguments,
    root: &RootProject,
) -> Result<ExitStatus> {
    let mode = FormatMode::from_cli(cli);
    let ProjectFiles {
        mut files,
        resolver,
        errors,
    } = project_files_in_path(&cli.files, root, config)?;
    config.report_discovery(files.len() + errors.len());
    if files.is_empty() && errors.is_empty() {
        return Ok(ExitStatus::Success);
    }
    files.retain(|file| !file.excluded_for(&resolver, |settings| &settings.formatter.exclude));
    let caches = PackageCacheMap::init(&files, &resolver, config);
    let mut results: Vec<_> = files
        .par_iter()
        .map(|file| {
            let settings = resolver.resolve(file.path());
            let result = super::catch_panic(|| {
                format_path(file, caches.get(settings), &settings.formatter, mode)
            });
            let result = match result {
                Ok(result) => result,
                Err(error) if mode == FormatMode::Check => {
                    Ok(FormatResult::InvalidOutput(error.to_string()))
                }
                Err(error) => Err(error)
                    .with_context(|| format!("Failed to format {}", file.path().display())),
            };
            (file.path(), result)
        })
        .collect();
    caches.persist();
    if !errors.is_empty() {
        results.extend(
            errors
                .iter()
                .map(|(path, message)| (path.as_path(), Ok(FormatResult::Io(message.clone())))),
        );
        results.sort_unstable_by_key(|(path, _)| *path);
    }
    let (mut changed, mut unchanged, mut failed) = (0, 0, false);
    let format = root.project.settings.output_format;
    let mut stdout = io::stdout().lock();
    if mode == FormatMode::Check && config.log_level > LogLevel::Silent {
        write_checks(&results, format, config.color, &mut stdout)?;
    }
    for (path, result) in &results {
        match result {
            Ok(result) => match result {
                FormatResult::Io(message) => {
                    if mode != FormatMode::Check {
                        config.log_error(format_args!(
                            "Failed to format {}: {message}",
                            relativize_path(path)
                        ));
                    }
                    failed = true;
                }
                FormatResult::Error { .. } | FormatResult::InvalidOutput(_) => failed = true,
                FormatResult::Unchanged => unchanged += 1,
                FormatResult::Formatted => changed += 1,
                FormatResult::Diff {
                    unformatted,
                    formatted,
                } => {
                    changed += 1;
                    if mode == FormatMode::Diff && config.log_level > LogLevel::Silent {
                        crate::printer::write_diff(
                            &mut io::stdout().lock(),
                            &diff(unformatted, formatted, Some(path)),
                            config.color,
                        )?;
                    }
                }
            },
            Err(err) => {
                config.log_error(format_args!("{err:#}"));
                failed = true;
            }
        }
    }
    if config.log_level >= LogLevel::Default
        && (format.is_human_readable() || mode == FormatMode::Diff)
        && changed + unchanged > 0
    {
        let line = summary(mode, changed, unchanged);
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

fn summary(mode: FormatMode, changed: usize, unchanged: usize) -> String {
    let (change, keep) = if mode == FormatMode::Write {
        ("reformatted", "left unchanged")
    } else {
        ("would be reformatted", "already formatted")
    };
    let mut parts = Vec::new();
    for (count, label) in [(changed, change), (unchanged, keep)] {
        if count > 0 {
            let plural = if count == 1 { "" } else { "s" };
            parts.push(format!("{count} file{plural} {label}"));
        }
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use stuff_linter::settings::types::OutputFormat;

    #[test]
    fn validation_error_has_a_record_without_an_edit() {
        let mut bytes = Vec::new();
        emit(OutputFormat::Json, false, &mut bytes, |emitter| {
            write_changed(
                emitter,
                Path::new("source.do"),
                &FormatResult::InvalidOutput(FormatModuleError::InvalidOutput.to_string()),
            )
        })
        .unwrap();
        let rows: Vec<serde_json::Value> = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["code"], "format-error");
        assert_eq!(rows[0]["filename"], "source.do");
        assert!(rows[0]["location"].is_null() && rows[0]["fix"].is_null());
    }
}
