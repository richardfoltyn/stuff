use crate::cache::{Cache, FileCacheKey};
use crate::fs::{diff, write_if_unchanged};
use anyhow::Result;
use ruff_text_size::{TextRange, TextSize};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};
use stuff_linter::{
    linter::{FixTable, lint_fix, lint_only},
    message::Diagnostic,
    settings::{
        LinterSettings,
        flags::{FixMode, Noqa},
        types::UnsafeFixes,
    },
};
use stuff_workspace::resolver::ResolvedFile;

pub(crate) struct Diagnostics {
    pub(crate) path: PathBuf,
    pub(crate) source: String,
    pub(crate) inner: Vec<Diagnostic>,
    pub(crate) fixed: FixTable,
    pub(crate) diff: Option<String>,
    pub(crate) write_failed: bool,
}

impl Diagnostics {
    pub(crate) fn io_error(path: PathBuf, message: String) -> Self {
        Self {
            path,
            source: String::new(),
            inner: vec![Diagnostic::io_error(message)],
            fixed: FixTable::new(),
            diff: None,
            write_failed: false,
        }
    }
}

pub(crate) fn lint_path(
    file: &ResolvedFile,
    cache: Option<&Cache>,
    settings: &LinterSettings,
    noqa: Noqa,
    mode: FixMode,
    unsafe_fixes: UnsafeFixes,
) -> Result<Diagnostics> {
    let bytes = match std::fs::read(file.target()) {
        Ok(bytes) => bytes,
        Err(error) => {
            return Ok(Diagnostics::io_error(
                file.path().to_owned(),
                error.to_string(),
            ));
        }
    };
    let cached = cache.filter(|_| noqa == Noqa::Enabled).and_then(|cache| {
        let key = FileCacheKey::new(
            file,
            &bytes,
            ("check", mode),
            (settings.rules_for_path(file.path()), unsafe_fixes),
        )?;
        Some((cache, key))
    });
    if let Some((cache, key)) = cached
        && cache.get(key)
    {
        return Ok(Diagnostics {
            path: file.path().to_owned(),
            source: String::new(),
            inner: Vec::new(),
            fixed: FixTable::new(),
            diff: None,
            write_failed: false,
        });
    }
    let diagnostics = lint_source(
        Some(file.path()),
        bytes,
        settings,
        noqa,
        mode,
        unsafe_fixes,
        Some(file.target()),
    )?;
    if let Some((cache, key)) = cached
        && diagnostics.inner.is_empty()
        && diagnostics.fixed.is_empty()
    {
        cache.update(key);
    }
    Ok(diagnostics)
}

pub(crate) fn lint_stdin(
    path: Option<&Path>,
    bytes: Vec<u8>,
    settings: &LinterSettings,
    noqa: Noqa,
    mode: FixMode,
    unsafe_fixes: UnsafeFixes,
) -> Result<Diagnostics> {
    lint_source(path, bytes, settings, noqa, mode, unsafe_fixes, None)
}

fn lint_source(
    filename: Option<&Path>,
    bytes: Vec<u8>,
    settings: &LinterSettings,
    noqa: Noqa,
    mode: FixMode,
    unsafe_fixes: UnsafeFixes,
    write_path: Option<&Path>,
) -> Result<Diagnostics> {
    let path = filename.unwrap_or_else(|| Path::new("-")).to_owned();
    let source = match String::from_utf8(bytes) {
        Ok(source) => source,
        Err(err) => {
            if write_path.is_none() && mode == FixMode::Apply {
                io::stdout().lock().write_all(err.as_bytes())?;
            }
            let valid = err.utf8_error().valid_up_to();
            let range = TextRange::empty(TextSize::try_from(valid)?);
            return Ok(Diagnostics {
                path,
                source: std::str::from_utf8(&err.as_bytes()[..valid])?.to_owned(),
                inner: vec![Diagnostic::invalid_syntax(range, "Invalid UTF-8".into())],
                fixed: FixTable::new(),
                diff: None,
                write_failed: false,
            });
        }
    };
    let mut diff_output = None;
    let (result, fixed, source) = if mode == FixMode::Generate {
        (
            lint_only(&path, settings, noqa, &source),
            FixTable::new(),
            source,
        )
    } else {
        let fixed = lint_fix(&path, noqa, unsafe_fixes, settings, &source)?;
        let changed = !fixed.fixed.is_empty();
        match (mode, write_path) {
            (FixMode::Apply, None) => io::stdout()
                .lock()
                .write_all(fixed.transformed.as_bytes())?,
            (FixMode::Apply, Some(target)) if changed => {
                if let Err(error) = write_if_unchanged(target, &source, &fixed.transformed) {
                    let mut failure = Diagnostics::io_error(path, format!("{error:#}"));
                    failure.write_failed = true;
                    return Ok(failure);
                }
            }
            (FixMode::Diff, _) if changed => {
                diff_output = Some(diff(&source, &fixed.transformed, filename));
            }
            _ => {}
        }
        let text = if fixed.result.diagnostics.is_empty() {
            String::new()
        } else {
            fixed.transformed.into_owned()
        };
        (fixed.result, fixed.fixed, text)
    };
    Ok(Diagnostics {
        path,
        source: if result.diagnostics.is_empty() {
            String::new()
        } else {
            source
        },
        inner: result.diagnostics,
        fixed,
        diff: diff_output,
        write_failed: false,
    })
}
