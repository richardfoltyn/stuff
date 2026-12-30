use crate::{diagnostics::Diagnostics, fs::relativize_path};
use anyhow::{Result, bail};
use ruff_diagnostics::{Applicability, Fix};
use ruff_source_file::LineIndex;
use ruff_text_size::{Ranged, TextRange, TextSize};
use serde::{Serialize, Serializer, ser::SerializeSeq};
use serde_json::{Value, json};
use similar::{ChangeTag, TextDiff};
use std::{cmp::Reverse, collections::BTreeMap, io::Write, path::Path};
use stuff_linter::{
    logging::LogLevel,
    message::{Diagnostic, DiagnosticKind},
    settings::{
        flags::FixMode,
        types::{OutputFormat, UnsafeFixes},
    },
};
use stuff_workspace::Settings;

pub(crate) struct Printer<'a> {
    pub(crate) settings: &'a Settings,
    pub(crate) mode: FixMode,
    pub(crate) level: LogLevel,
    pub(crate) color: bool,
}

#[derive(Serialize)]
struct ExpandedStatistics {
    code: Option<&'static str>,
    name: &'static str,
    count: usize,
    fixable: bool,
    fixable_count: usize,
}

impl Printer<'_> {
    fn applicable(&self, diagnostic: &Diagnostic) -> bool {
        diagnostic
            .fix
            .as_ref()
            .is_some_and(|fix| fix.applies(self.settings.unsafe_fixes.required_applicability()))
    }

    pub(crate) fn write_statistics(
        &self,
        files: &[Diagnostics],
        writer: &mut dyn Write,
    ) -> Result<()> {
        // Keep the unsupported JSON Lines error and its exit status in silent mode.
        if self.level == LogLevel::Silent && self.settings.output_format != OutputFormat::JsonLines
        {
            return Ok(());
        }
        let mut groups = BTreeMap::new();
        for diagnostic in files.iter().flat_map(|file| &file.inner) {
            let name = diagnostic.name();
            let group = groups.entry(name).or_insert(ExpandedStatistics {
                code: (diagnostic.kind != DiagnosticKind::InvalidSyntax)
                    .then_some(diagnostic.code()),
                name,
                count: 0,
                fixable: true,
                fixable_count: 0,
            });
            group.count += 1;
            group.fixable_count += usize::from(self.applicable(diagnostic));
            group.fixable = group.count == group.fixable_count;
        }
        let mut rows: Vec<_> = groups.into_values().collect();
        if rows.is_empty() {
            return Ok(());
        }
        rows.sort_by_key(|row| Reverse(row.count));
        match self.settings.output_format {
            OutputFormat::Json => writeln!(writer, "{}", serde_json::to_string_pretty(&rows)?)?,
            OutputFormat::JsonLines => {
                bail!("Unsupported serialization format for statistics: JsonLines")
            }
            OutputFormat::Concise | OutputFormat::Full => {
                let digits = rows[0].count.to_string().len();
                let width = rows
                    .iter()
                    .filter_map(|row| row.code.map(str::len))
                    .max()
                    .unwrap_or_default();
                let any = rows.iter().any(|row| row.fixable_count > 0);
                for row in rows {
                    let marker = if !any {
                        ""
                    } else if row.fixable {
                        "[*] "
                    } else if row.fixable_count > 0 {
                        "[-] "
                    } else {
                        "[ ] "
                    };
                    let code = row.code.unwrap_or_default();
                    writeln!(
                        writer,
                        "{:>digits$}\t{}\t{marker}{}",
                        row.count,
                        paint(self.color, "1;31", &format!("{code:width$}")),
                        row.name
                    )?;
                }
                self.write_summary_text(files, writer)?;
            }
        }
        Ok(())
    }

    pub(crate) fn write_once(&self, files: &[Diagnostics], writer: &mut dyn Write) -> Result<()> {
        if self.level == LogLevel::Silent {
            return Ok(());
        }
        let format = self.settings.output_format;
        let show = !self.settings.fix_only && self.mode != FixMode::Diff;
        if show || files.iter().any(|file| file.failed) {
            emit(format, self.color, writer, |emitter| {
                for file in files
                    .iter()
                    .filter(|file| !file.inner.is_empty() && (show || file.failed))
                {
                    let index = LineIndex::from_source_text(&file.source);
                    for diagnostic in &file.inner {
                        emitter.write(
                            &Report {
                                path: &file.path,
                                source: &file.source,
                                index: &index,
                                range: diagnostic.range(),
                                code: diagnostic.code(),
                                name: diagnostic.name(),
                                has_source: matches!(
                                    diagnostic.kind,
                                    DiagnosticKind::Rule(_) | DiagnosticKind::InvalidSyntax
                                ),
                                message: &diagnostic.message,
                                fix: diagnostic.fix.as_ref(),
                                help: diagnostic.fix_title.as_deref(),
                                formatted: None,
                            },
                            self.mode != FixMode::Apply && self.applicable(diagnostic),
                        )?;
                    }
                }
                Ok(())
            })?;
        }
        if format.is_human_readable() {
            if self.settings.show_fixes {
                write_fixes(files, writer)?;
            }
            self.write_summary_text(files, writer)?;
        }
        Ok(())
    }

    fn write_summary_text(&self, files: &[Diagnostics], writer: &mut dyn Write) -> Result<()> {
        if self.level < LogLevel::Default {
            return Ok(());
        }
        let show = !self.settings.fix_only && self.mode != FixMode::Diff;
        let fixed: usize = files.iter().flat_map(|file| file.fixed.values()).sum();
        let remaining: usize = files.iter().map(|file| file.inner.len()).sum();
        let mut fixable = 0;
        let mut hidden = 0;
        for diagnostic in files.iter().flat_map(|file| &file.inner) {
            if self.applicable(diagnostic) {
                fixable += 1;
            } else if self.settings.unsafe_fixes == UnsafeFixes::Hint
                && diagnostic
                    .fix
                    .as_ref()
                    .is_some_and(|fix| fix.applicability() == Applicability::Unsafe)
            {
                hidden += 1;
            }
        }
        let total = fixed + if show { remaining } else { 0 };
        let suffix = if total == 1 { "" } else { "s" };
        let es = if hidden == 1 { "" } else { "es" };
        if show {
            if fixed > 0 {
                writeln!(
                    writer,
                    "Found {total} error{suffix} ({fixed} fixed, {remaining} remaining)."
                )?;
            } else if remaining > 0 {
                writeln!(writer, "Found {total} error{suffix}.")?;
            } else {
                writeln!(
                    writer,
                    "{}",
                    paint(self.color, "1;32", "All checks passed!")
                )?;
            }
            if fixable > 0 {
                write!(
                    writer,
                    "[{}] {fixable} fixable with `--fix`",
                    paint(self.color, "36", "*")
                )?;
                if hidden > 0 {
                    write!(
                        writer,
                        " ({hidden} unsafe fix{es} available with `--fix --unsafe-fixes`)"
                    )?;
                }
                writeln!(writer, ".")?;
            } else if hidden > 0 {
                writeln!(
                    writer,
                    "{hidden} unsafe fix{es} available with `--fix --unsafe-fixes`."
                )?;
            }
        } else if fixed > 0 || hidden > 0 {
            let diff = self.mode == FixMode::Diff;
            if fixed > 0 {
                let verb = if diff { "Would fix" } else { "Fixed" };
                write!(writer, "{verb} {fixed} error{suffix}")?;
            } else {
                write!(
                    writer,
                    "No errors {}fixed",
                    if diff { "would be " } else { "" }
                )?;
            }
            if hidden > 0 {
                let extra = if fixed > 0 { "additional " } else { "" };
                write!(
                    writer,
                    " ({hidden} {extra}fix{es} available with `--unsafe-fixes`)"
                )?;
            }
            writeln!(writer, ".")?;
        }
        Ok(())
    }
}

fn write_fixes(files: &[Diagnostics], writer: &mut dyn Write) -> Result<()> {
    let fixed: usize = files.iter().flat_map(|file| file.fixed.values()).sum();
    if fixed > 0 {
        let plural = if fixed == 1 { "" } else { "s" };
        writeln!(writer, "\nFixed {fixed} error{plural}:")?;
        for file in files.iter().filter(|file| !file.fixed.is_empty()) {
            writeln!(writer, "- {}:", relativize_path(&file.path))?;
            let mut counts: Vec<_> = file.fixed.iter().collect();
            counts.sort_by_key(|(_, count)| Reverse(**count));
            for (rule, count) in counts {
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
    Ok(())
}

pub(crate) struct Report<'a> {
    pub path: &'a Path,
    pub source: &'a str,
    pub index: &'a LineIndex,
    pub range: TextRange,
    pub code: &'static str,
    pub name: &'static str,
    pub has_source: bool,
    pub message: &'a str,
    pub fix: Option<&'a Fix>,
    pub help: Option<&'a str>,
    pub formatted: Option<&'a str>,
}

pub(crate) enum Emitter<'a> {
    Json(&'a mut dyn FnMut(&Value) -> serde_json::Result<()>),
    JsonLines(&'a mut dyn Write),
    Text(&'a mut dyn Write, OutputFormat, bool),
}

/// Serialize a sorted stream one report at a time. Let serde own the array
/// delimiters and indentation, including the empty-array case.
pub(crate) fn emit(
    format: OutputFormat,
    color: bool,
    writer: &mut dyn Write,
    reports: impl FnOnce(&mut Emitter) -> Result<()>,
) -> Result<()> {
    match format {
        OutputFormat::Json => {
            let mut serializer = serde_json::Serializer::pretty(writer);
            let mut records = serializer.serialize_seq(None)?;
            reports(&mut Emitter::Json(&mut |record| {
                records.serialize_element(record)
            }))?;
            records.end()?;
            Ok(())
        }
        OutputFormat::JsonLines => reports(&mut Emitter::JsonLines(writer)),
        OutputFormat::Full | OutputFormat::Concise => {
            reports(&mut Emitter::Text(writer, format, color))
        }
    }
}

impl Emitter<'_> {
    pub(crate) fn machine_readable(&self) -> bool {
        !matches!(self, Self::Text(..))
    }

    pub(crate) fn write(&mut self, report: &Report, fixable: bool) -> Result<()> {
        match self {
            Self::Json(write) => write(&json_record(report))?,
            Self::JsonLines(writer) => writeln!(writer, "{}", json_record(report))?,
            Self::Text(writer, format, color) => {
                write_text(*writer, report, fixable, *format, *color)?;
            }
        }
        Ok(())
    }
}

/// Keep unified patches byte-exact for pipes unless color was requested.
pub(crate) fn write_diff(writer: &mut impl Write, patch: &str, color: bool) -> Result<()> {
    if !color {
        writer.write_all(patch.as_bytes())?;
        return Ok(());
    }
    for (number, line) in patch.split_inclusive('\n').enumerate() {
        let style = match line.as_bytes().first() {
            Some(b'-') => "31",
            Some(b'+') => "32",
            _ => {
                writer.write_all(line.as_bytes())?;
                continue;
            }
        };
        if number < 2 && (line.starts_with("--- ") || line.starts_with("+++ ")) {
            writeln!(
                writer,
                "{}{}",
                &line[..4],
                paint(true, style, line[4..].trim_end_matches('\n'))
            )?;
        } else {
            write!(
                writer,
                "{}{}",
                paint(true, style, &line[..1]),
                paint(true, style, &line[1..])
            )?;
        }
    }
    Ok(())
}

fn paint(color: bool, style: &str, value: &str) -> String {
    if color {
        format!("\x1b[{style}m{value}\x1b[0m")
    } else {
        value.to_owned()
    }
}

fn write_text(
    writer: &mut dyn Write,
    report: &Report,
    fixable: bool,
    format: OutputFormat,
    color: bool,
) -> Result<()> {
    let source = report.source;
    let index = report.index;
    let at = index.line_column(report.range.start(), source);
    let name = relativize_path(report.path);
    let location = if report.has_source || report.code == "E902" || format == OutputFormat::Full {
        format!("{name}:{}:{}", at.line, at.column)
    } else {
        name
    };
    let marker = if fixable {
        format!(" [{}]", paint(color, "36", "*"))
    } else {
        String::new()
    };
    let separator = if report.name == report.code { ":" } else { "" };
    let message = format!(
        "{}{separator}{marker} {}",
        paint(color, "1;31", report.code),
        report.message
    );
    if format == OutputFormat::Concise {
        writeln!(writer, "{location}: {message}")?;
        return Ok(());
    }
    writeln!(writer, "{message}\n --> {location}")?;
    if let Some(formatted) = report.formatted {
        write_patch(writer, source, formatted, color)?;
    } else if report.has_source {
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
        let count = source[report.range]
            .split(['\n', '\r'])
            .next()
            .unwrap_or_default()
            .chars()
            .count()
            .max(1);
        writeln!(
            writer,
            "{0:width$} |\n{1} | {line}\n{0:width$} | {prefix}{2}\n{0:width$} |",
            "",
            at.line,
            "^".repeat(count)
        )?;
        if let Some(title) = report.help {
            writeln!(writer, "help: {title}")?;
        }
    }
    writeln!(writer)?;
    Ok(())
}

fn write_patch(writer: &mut dyn Write, source: &str, formatted: &str, color: bool) -> Result<()> {
    let diff = TextDiff::from_lines(source, formatted);
    let width = formatted.lines().count().to_string().len();
    writeln!(writer, "{:width$} |", "")?;
    for (group_index, group) in diff.grouped_ops(3).iter().enumerate() {
        if group_index > 0 {
            writeln!(writer, "...")?;
        }
        for change in group.iter().flat_map(|op| diff.iter_changes(op)) {
            let number = change.new_index().map_or_default(|i| (i + 1).to_string());
            let sign = match change.tag() {
                ChangeTag::Equal => "|".to_owned(),
                ChangeTag::Delete => paint(color, "31", "-"),
                ChangeTag::Insert => paint(color, "32", "+"),
            };
            let text = change.value().trim_end_matches(['\r', '\n']);
            let gap = if text.is_empty() { "" } else { " " };
            writeln!(writer, "{number:>width$} {sign}{gap}{text}")?;
        }
    }
    writeln!(writer, "{:width$} |", "")?;
    Ok(())
}

fn json_record(report: &Report) -> Value {
    let location = |offset: TextSize| {
        if !report.has_source && report.code != "E902" {
            return Value::Null;
        }
        let at = report.index.line_column(offset, report.source);
        json!({"row":at.line.get(),"column":at.column.get()})
    };
    let fix = report.fix.map(|fix| {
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
        json!({"applicability":applicability,"edits":edits,"message":report.help})
    });

    json!({
        "cell":null, "code":report.code,
        "end_location":location(report.range.end()),
        "filename":report.path.to_string_lossy(), "fix":fix, "location":location(report.range.start()),
        "message":report.message,
        "name":report.name,
        "noqa_row":(report.has_source && report.name != report.code).then(||report.index.line_index(report.range.start()).get()),
        "severity":"error", "url":null,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use stuff_workspace::configuration::Configuration;

    #[test]
    fn validation_failure_preserves_sibling_diagnostics() {
        let mut settings = Configuration::default()
            .into_settings(Path::new("."))
            .unwrap();
        settings.output_format = OutputFormat::Json;
        let printer = Printer {
            settings: &settings,
            mode: FixMode::Apply,
            level: LogLevel::Default,
            color: false,
        };
        let error = anyhow::anyhow!("Fix changed the parsed operation");
        let files = [
            Diagnostics::internal_error("a.do".into(), &error),
            Diagnostics::io_error("b.do".into(), "unreadable".into()),
        ];
        let mut bytes = Vec::new();
        printer.write_once(&files, &mut bytes).unwrap();
        let rows: Vec<Value> = serde_json::from_slice(&bytes).unwrap();
        assert!(files[0].failed);
        assert_eq!(rows[0]["code"], "internal-error");
        assert!(rows[0]["location"].is_null() && rows[0]["fix"].is_null());
        assert_eq!(rows[1]["code"], "E902");
        assert_eq!(bytes, serde_json::to_vec_pretty(&rows).unwrap());
        bytes.clear();
        printer.write_once(&[], &mut bytes).unwrap();
        assert_eq!(bytes, b"[]");
    }
}
