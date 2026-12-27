use serde::Deserialize;
use std::{collections::BTreeMap, path::PathBuf};
use stuff_linter::{RuleSelector, settings::types::OutputFormat};
use stuff_stata_formatter::options::{IndentStyle, IndentWidth, LineWidth};

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct Options {
    pub extend: Option<PathBuf>,
    pub exclude: Option<Vec<String>>,
    pub extend_exclude: Vec<String>,
    pub force_exclude: Option<bool>,
    pub respect_gitignore: Option<bool>,
    pub fix: Option<bool>,
    pub fix_only: Option<bool>,
    pub unsafe_fixes: Option<bool>,
    pub show_fixes: Option<bool>,
    pub output_format: Option<OutputFormat>,
    pub line_length: Option<LineWidth>,
    pub indent_width: Option<IndentWidth>,
    pub lint: LintOptions,
    pub format: FormatOptions,
}

pub type PerFileIgnores = BTreeMap<String, Vec<RuleSelector>>;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct LintOptions {
    pub exclude: Option<Vec<String>>,
    pub select: Option<Vec<RuleSelector>>,
    pub ignore: Vec<RuleSelector>,
    pub extend_select: Vec<RuleSelector>,
    pub fixable: Option<Vec<RuleSelector>>,
    pub unfixable: Vec<RuleSelector>,
    pub extend_fixable: Vec<RuleSelector>,
    pub per_file_ignores: Option<PerFileIgnores>,
    pub extend_per_file_ignores: PerFileIgnores,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct FormatOptions {
    pub exclude: Option<Vec<String>>,
    pub indent_style: Option<IndentStyle>,
}
