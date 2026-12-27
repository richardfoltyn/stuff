use crate::options::Options;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

#[must_use]
pub fn settings_toml(directory: &Path) -> Option<PathBuf> {
    [".stuff.toml", "stuff.toml"]
        .into_iter()
        .map(|name| directory.join(name))
        .find(|path| path.is_file())
}

#[must_use]
pub fn find_settings_toml(path: &Path) -> Option<PathBuf> {
    path.ancestors().find_map(settings_toml)
}

pub(crate) fn load_options(path: &Path) -> Result<Options> {
    let source = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    toml::from_str(&source).with_context(|| format!("Failed to parse {}", path.display()))
}
