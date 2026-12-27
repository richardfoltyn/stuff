use crate::args::HelpFormat;
use anyhow::{Result, ensure};
use std::io::{self, Write};
use stuff_workspace::options::Options;

pub(crate) fn config(key: Option<&str>, format: HelpFormat) -> Result<()> {
    let mut out = io::stdout().lock();
    let mut fields = Options::metadata();
    if let Some(key) = key {
        if let Some(field) = fields.get(key) {
            match format {
                HelpFormat::Text => {
                    writeln!(
                        out,
                        "{}\n\nDefault value: {}\nType: {}\nExample usage:\n```toml",
                        field.doc, field.default, field.value_type
                    )?;
                    if let Some((group, _)) = key.split_once('.') {
                        writeln!(out, "[{group}]")?;
                    }
                    writeln!(out, "{}\n```", field.example)?;
                }
                HelpFormat::Json => writeln!(out, "{}", serde_json::to_string_pretty(field)?)?,
            }
            return Ok(());
        }
        let prefix = format!("{key}.");
        fields = fields
            .into_iter()
            .filter_map(|(name, field)| Some((name.strip_prefix(&prefix)?.to_owned(), field)))
            .collect();
        ensure!(!fields.is_empty(), "Unknown option: {key}");
    }
    match format {
        HelpFormat::Text => {
            let mut last = None;
            for name in fields.keys() {
                let section = name.split('.').next().unwrap();
                if last != Some(section) {
                    writeln!(out, "{section}")?;
                }
                last = Some(section);
            }
        }
        HelpFormat::Json => writeln!(out, "{}", serde_json::to_string_pretty(&fields)?)?,
    }
    Ok(())
}
