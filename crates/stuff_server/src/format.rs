use anyhow::{Context, Result};
use std::path::Path;
use stuff_stata_formatter::{FormatModuleError, format_module_source};
use stuff_workspace::FormatterSettings;

pub(crate) fn format(
    source: &str,
    path: &Path,
    settings: FormatterSettings,
) -> Result<Option<String>> {
    match format_module_source(source, settings.options) {
        Ok(printed) if printed.as_code() == source => Ok(None),
        Ok(printed) => Ok(Some(printed.into_code())),
        Err(FormatModuleError::ParseError(err)) => {
            eprintln!("Unable to format {}: {}", path.display(), err.error);
            Ok(None)
        }
        Err(err) => Err(err).with_context(|| format!("Failed to format {}", path.display())),
    }
}
