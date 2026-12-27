use crate::args::HelpFormat;
use anyhow::{Context, Result};
use serde::Serialize;
use std::io::{self, Write};
use stuff_linter::registry::Rule;

#[derive(Serialize)]
struct Explanation {
    name: &'static str,
    code: &'static str,
    linter: &'static str,
    summary: &'static str,
    message_formats: [&'static str; 1],
    fix: &'static str,
    fix_availability: &'static str,
    #[expect(clippy::struct_field_names)]
    explanation: &'static str,
    preview: bool,
}

impl Explanation {
    fn from_rule(rule: Rule) -> Self {
        Self {
            name: rule.name(),
            code: rule.noqa_code(),
            linter: rule.linter().name,
            summary: rule.summary(),
            message_formats: [rule.summary()],
            fix: if rule == Rule::StarComment {
                "Fix is always available."
            } else {
                "Fix is always available. Reads of stored command text can make a fix unsafe."
            },
            fix_availability: "Always",
            explanation: rule.explanation(),
            preview: false,
        }
    }
    fn write_text(&self, out: &mut impl Write) -> Result<()> {
        writeln!(
            out,
            "# {} ({})\n\n{}\n\n{}",
            self.name, self.code, self.fix, self.explanation
        )?;
        Ok(())
    }
}

pub(crate) fn rule(code: Option<&str>, format: HelpFormat) -> Result<()> {
    let mut out = io::stdout().lock();
    if let Some(code) = code {
        let rule = Rule::from_code(code).with_context(|| format!("Unknown rule: {code}"))?;
        let info = Explanation::from_rule(rule);
        match format {
            HelpFormat::Text => info.write_text(&mut out)?,
            HelpFormat::Json => serde_json::to_writer_pretty(out, &info)?,
        }
    } else {
        let rules: Vec<_> = Rule::ALL
            .iter()
            .copied()
            .map(Explanation::from_rule)
            .collect();
        match format {
            HelpFormat::Text => {
                for info in rules {
                    info.write_text(&mut out)?;
                    writeln!(out)?;
                }
            }
            HelpFormat::Json => serde_json::to_writer_pretty(out, &rules)?,
        }
    }
    Ok(())
}
