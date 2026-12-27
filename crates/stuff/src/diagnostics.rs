use crate::fs::{diff, write_if_unchanged};
use anyhow::{Context, Result};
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

pub(crate) struct Diagnostics {
    pub(crate) path: PathBuf,
    pub(crate) source: String,
    pub(crate) inner: Vec<Diagnostic>,
    pub(crate) fixed: FixTable,
    pub(crate) diff: Option<String>,
}

pub(crate) fn lint_path(
    path: &Path,
    settings: &LinterSettings,
    noqa: Noqa,
    mode: FixMode,
    unsafe_fixes: UnsafeFixes,
) -> Result<Diagnostics> {
    let bytes =
        std::fs::read(path).with_context(|| format!("Failed to read {}", path.display()))?;
    lint_source(Some(path), bytes, settings, noqa, mode, unsafe_fixes, false)
}

pub(crate) fn lint_stdin(
    path: Option<&Path>,
    bytes: Vec<u8>,
    settings: &LinterSettings,
    noqa: Noqa,
    mode: FixMode,
    unsafe_fixes: UnsafeFixes,
) -> Result<Diagnostics> {
    lint_source(path, bytes, settings, noqa, mode, unsafe_fixes, true)
}

fn lint_source(
    filename: Option<&Path>,
    bytes: Vec<u8>,
    settings: &LinterSettings,
    noqa: Noqa,
    mode: FixMode,
    unsafe_fixes: UnsafeFixes,
    stdin: bool,
) -> Result<Diagnostics> {
    let path = filename.unwrap_or_else(|| Path::new("-")).to_owned();
    let source = match String::from_utf8(bytes) {
        Ok(source) => source,
        Err(err) => {
            if stdin && mode == FixMode::Apply {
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
        match mode {
            FixMode::Apply if stdin => io::stdout()
                .lock()
                .write_all(fixed.transformed.as_bytes())?,
            FixMode::Apply if changed => write_if_unchanged(&path, &source, &fixed.transformed)?,
            FixMode::Diff if changed => {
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
    })
}
