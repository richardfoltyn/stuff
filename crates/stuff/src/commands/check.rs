use crate::ExitStatus;
use anyhow::{Context, Result, ensure};
use ruff_source_file::LineIndex;
use ruff_text_size::{Ranged, TextSize};
use std::io::{self, Write};
use std::path::PathBuf;
use stuff_stata_parser::{ParseOptions, parse_unchecked};

pub(crate) fn check(files: &[PathBuf]) -> Result<ExitStatus> {
    ensure!(!files.is_empty(), "Expected at least one source file");
    let mut output = io::stdout().lock();
    let mut status = ExitStatus::Success;
    for path in files {
        let bytes =
            std::fs::read(path).with_context(|| format!("Failed to read {}", path.display()))?;
        let source = match std::str::from_utf8(&bytes) {
            Ok(source) => source,
            Err(error) => {
                let prefix = std::str::from_utf8(&bytes[..error.valid_up_to()])?;
                let location = LineIndex::from_source_text(prefix)
                    .line_column(TextSize::try_from(prefix.len())?, prefix);
                writeln!(
                    output,
                    "{}:{}:{}: invalid-syntax: Invalid UTF-8",
                    path.display(),
                    location.line,
                    location.column
                )?;
                status = ExitStatus::Failure;
                continue;
            }
        };
        let parsed = parse_unchecked(source, ParseOptions::default());
        if parsed.has_syntax_errors() {
            let lines = LineIndex::from_source_text(source);
            for error in parsed.errors() {
                let location = lines.line_column(error.start(), source);
                writeln!(
                    output,
                    "{}:{}:{}: invalid-syntax: {}",
                    path.display(),
                    location.line,
                    location.column,
                    error.error
                )?;
            }
            status = ExitStatus::Failure;
        }
    }
    Ok(status)
}
