use crate::args::HelpFormat;
use anyhow::Result;
use std::io::{self, Write};
use stuff_linter::registry::Linter;

pub(crate) fn linter(format: HelpFormat) -> Result<()> {
    let mut out = io::stdout().lock();
    match format {
        HelpFormat::Text => {
            for family in Linter::ALL {
                writeln!(out, "{:>4} {}", family.prefix, family.name)?;
            }
        }
        HelpFormat::Json => writeln!(out, "{}", serde_json::to_string_pretty(Linter::ALL)?)?,
    }
    Ok(())
}
