use crate::{diagnostics::Diagnostics, fs::relativize_path};
use anyhow::Result;
use ruff_diagnostics::Applicability;
use ruff_source_file::LineIndex;
use ruff_text_size::{Ranged, TextRange, TextSize};
use serde_json::{Value, json};
use std::io::Write;
use stuff_linter::{
    message::Diagnostic,
    registry::Rule,
    settings::{flags::FixMode, types::OutputFormat},
};
use stuff_workspace::Settings;

pub(crate) struct Printer<'a> {
    pub(crate) settings: &'a Settings,
    pub(crate) mode: FixMode,
    pub(crate) quiet: bool,
}

impl Printer<'_> {
    pub(crate) fn write_once(&self, files: &[Diagnostics], writer: &mut dyn Write) -> Result<()> {
        let show = !self.settings.fix_only && self.mode != FixMode::Diff;
        let format = self.settings.output_format;
        let mut records = Vec::new();
        let mut fixable = 0;
        if show {
            for file in files.iter().filter(|file| !file.inner.is_empty()) {
                let index = LineIndex::from_source_text(&file.source);
                for diagnostic in &file.inner {
                    let applicable = diagnostic.fix.as_ref().is_some_and(|fix| {
                        fix.applies(self.settings.unsafe_fixes.required_applicability())
                    });
                    fixable += usize::from(applicable);
                    match format {
                        OutputFormat::Json => records.push(json_record(file, &index, diagnostic)),
                        OutputFormat::JsonLines => {
                            writeln!(writer, "{}", json_record(file, &index, diagnostic))?;
                        }
                        OutputFormat::Full | OutputFormat::Concise => {
                            write_text(writer, file, &index, diagnostic, applicable, format)?;
                        }
                    }
                }
            }
            if format == OutputFormat::Json {
                serde_json::to_writer_pretty(&mut *writer, &records)?;
            }
        }
        if !self.quiet && matches!(format, OutputFormat::Full | OutputFormat::Concise) {
            self.write_summary_text(files, writer, show, fixable)?;
        }
        writer.flush()?;
        Ok(())
    }

    fn write_summary_text(
        &self,
        files: &[Diagnostics],
        writer: &mut dyn Write,
        show: bool,
        fixable: usize,
    ) -> Result<()> {
        let fixed: usize = files.iter().flat_map(|file| file.fixed.values()).sum();
        let remaining: usize = files.iter().map(|file| file.inner.len()).sum();
        let total = fixed + if show { remaining } else { 0 };
        let suffix = if total == 1 { "" } else { "s" };
        if fixed > 0 && self.settings.show_fixes {
            let plural = if fixed == 1 { "" } else { "s" };
            writeln!(writer, "Fixed {fixed} error{plural}:")?;
            for file in files.iter().filter(|file| !file.fixed.is_empty()) {
                writeln!(writer, "- {}:", relativize_path(&file.path))?;
                for (rule, count) in &file.fixed {
                    writeln!(
                        writer,
                        "    {count} × {} ({})",
                        rule.noqa_code(),
                        rule.name()
                    )?;
                }
            }
            writeln!(writer)?;
        }
        if show {
            if fixed > 0 {
                writeln!(
                    writer,
                    "Found {total} error{suffix} ({fixed} fixed, {remaining} remaining)."
                )?;
            } else if remaining > 0 {
                writeln!(writer, "Found {total} error{suffix}.")?;
            } else {
                writeln!(writer, "All checks passed!")?;
            }
            if fixable > 0 {
                writeln!(writer, "[*] {fixable} fixable with `--fix`.")?;
            }
        } else if fixed > 0 {
            let verb = if self.mode == FixMode::Diff {
                "Would fix"
            } else {
                "Fixed"
            };
            writeln!(writer, "{verb} {fixed} error{suffix}.")?;
        }
        Ok(())
    }
}

fn write_text(
    writer: &mut dyn Write,
    file: &Diagnostics,
    index: &LineIndex,
    diagnostic: &Diagnostic,
    fixable: bool,
    format: OutputFormat,
) -> Result<()> {
    let source = &file.source;
    let at = index.line_column(diagnostic.start(), source);
    let name = relativize_path(&file.path);
    let location = format!("{name}:{}:{}", at.line, at.column);
    let marker = if fixable { " [*]" } else { "" };
    let message = format!("{}{marker} {}", diagnostic.code(), diagnostic.message);
    if format == OutputFormat::Concise {
        writeln!(writer, "{location}: {message}")?;
    } else {
        let line = &source[TextRange::new(
            index.line_start(at.line, source),
            index.line_end(at.line, source),
        )];
        let line = line
            .trim_end_matches(['\n', '\r'])
            .trim_start_matches('\u{feff}');
        let width = at.line.to_string().len();
        let prefix: String = line
            .chars()
            .take(at.column.to_zero_indexed())
            .map(|ch| if ch == '\t' { '\t' } else { ' ' })
            .collect();
        let count = source[diagnostic.range()]
            .split(['\n', '\r'])
            .next()
            .unwrap_or_default()
            .chars()
            .count()
            .max(1);
        writeln!(
            writer,
            "{message}\n --> {location}\n{0:width$} |\n{1} | {line}\n{0:width$} | {prefix}{2}\n{0:width$} |",
            "",
            at.line,
            "^".repeat(count)
        )?;
        if let Some(title) = &diagnostic.fix_title {
            writeln!(writer, "help: {title}")?;
        }
        writeln!(writer)?;
    }
    Ok(())
}

fn json_record(file: &Diagnostics, index: &LineIndex, diagnostic: &Diagnostic) -> Value {
    let location = |offset: TextSize| {
        let at = index.line_column(offset, &file.source);
        json!({"row":at.line.get(),"column":at.column.get()})
    };
    let fix = diagnostic.fix.as_ref().map(|fix| {
        let edits: Vec<_> = fix
            .edits()
            .iter()
            .map(|edit| {
                json!({
                    "content":edit.content().unwrap_or_default(),
                    "location":location(edit.start()),
                    "end_location":location(edit.end())
                })
            })
            .collect();
        let applicability = match fix.applicability() {
            Applicability::Safe => "safe",
            Applicability::Unsafe => "unsafe",
            Applicability::DisplayOnly => "display-only",
        };
        json!({"applicability":applicability,"edits":edits,"message":diagnostic.fix_title})
    });
    json!({
        "cell":null, "code":diagnostic.code(),
        "end_location":location(diagnostic.end()),
        "filename":file.path, "fix":fix, "location":location(diagnostic.start()),
        "message":diagnostic.message,
        "name":diagnostic.rule.map_or("invalid-syntax",Rule::name),
        "noqa_row":diagnostic.rule.map(|_|index.line_index(diagnostic.start()).get()),
        "severity":"error", "url":null,
    })
}
