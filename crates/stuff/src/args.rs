use anyhow::{Context, Result, ensure};
use std::num::NonZeroU16;
use std::path::PathBuf;
use stuff_linter::{RuleSelector, settings::types::OutputFormat};
use stuff_workspace::{
    configuration::Configuration,
    options::{LintOptions, Options, PerFileIgnores},
    resolver::ConfigurationTransformer,
};

use clap::Parser;
use clap::builder::Styles;
use clap::builder::styling::{AnsiColor, Effects};

#[derive(Debug, Default, Clone, clap::Args)]
pub struct GlobalConfigArgs {
    /// Path to a configuration file or a TOML key-value override.
    #[arg(long, global = true, value_name = "CONFIG_OPTION")]
    config: Vec<String>,
    /// Ignore all configuration files.
    #[arg(long, global = true)]
    isolated: bool,
    /// Omit summaries.
    #[arg(short, long, global = true)]
    pub(crate) quiet: bool,
}

const STYLES: Styles = Styles::styled()
    .header(AnsiColor::Green.on_default().effects(Effects::BOLD))
    .usage(AnsiColor::Green.on_default().effects(Effects::BOLD))
    .literal(AnsiColor::Cyan.on_default().effects(Effects::BOLD))
    .placeholder(AnsiColor::Cyan.on_default());

#[derive(Debug, Parser)]
#[command(
    name = "stuff",
    about = "Stuff: A Stata linter and code formatter.",
    after_help = "For help with a specific command, see: `stuff help <command>`.",
    version,
    styles = STYLES
)]
pub struct Args {
    #[command(subcommand)]
    pub(crate) command: Command,
    #[clap(flatten)]
    pub(crate) global_options: GlobalConfigArgs,
}

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    /// Run the Stuff linter on the given files or directories.
    Check(Box<CheckCommand>),
    /// Run the Stuff formatter on the given files or directories.
    ///
    /// Stuff formats expressions before Stata expands macros. If macros supply
    /// quotes around part of a statement, spacing changes can alter the string.
    /// Append `// fmt: skip` to that statement to preserve its exact text.
    Format(FormatCommand),
    /// Display Stuff's version
    Version {
        #[arg(long, value_enum, default_value = "text")]
        output_format: HelpFormat,
    },
}

#[derive(Debug, Clone, clap::Args)]
#[expect(clippy::struct_excessive_bools)]
struct FileSelection {
    /// File patterns to exclude.
    #[arg(long, value_delimiter = ',')]
    exclude: Option<Vec<String>>,
    /// Additional file patterns to exclude.
    #[arg(long, value_delimiter = ',')]
    extend_exclude: Vec<String>,
    /// Apply exclusions to explicitly supplied files.
    #[arg(long, overrides_with = "no_force_exclude")]
    force_exclude: bool,
    #[arg(long, overrides_with = "force_exclude", hide = true)]
    no_force_exclude: bool,
    /// Respect ignore files during discovery (enabled by default).
    #[arg(long, overrides_with = "no_respect_gitignore")]
    respect_gitignore: bool,
    #[arg(long, overrides_with = "respect_gitignore", hide = true)]
    no_respect_gitignore: bool,
}

#[derive(Clone, Debug, clap::Parser)]
#[expect(clippy::struct_excessive_bools)]
pub struct CheckCommand {
    #[command(flatten)]
    cli: CheckArguments,
    #[command(flatten)]
    files: FileSelection,
    /// Apply fixes to resolve lint violations.
    #[arg(long, overrides_with = "no_fix")]
    fix: bool,
    #[arg(long, overrides_with = "fix", hide = true)]
    no_fix: bool,
    /// Apply fixes without reporting remaining violations.
    #[arg(long, overrides_with = "no_fix_only")]
    fix_only: bool,
    #[arg(long, overrides_with = "fix_only", hide = true)]
    no_fix_only: bool,
    /// Include fixes that may not retain the original intent.
    #[arg(long, overrides_with = "no_unsafe_fixes")]
    unsafe_fixes: bool,
    #[arg(long, overrides_with = "unsafe_fixes", hide = true)]
    no_unsafe_fixes: bool,
    /// Enumerate fixed violations.
    #[arg(long, overrides_with = "no_show_fixes")]
    show_fixes: bool,
    #[arg(long, overrides_with = "show_fixes", hide = true)]
    no_show_fixes: bool,
    /// Output serialization format for violations.
    #[arg(long, value_enum)]
    output_format: Option<OutputFormat>,
    /// Select rules by code, prefix or ALL.
    #[arg(long, value_delimiter = ',', help_heading = "Rule selection")]
    select: Option<Vec<RuleSelector>>,
    /// Disable matching rules.
    #[arg(long, value_delimiter = ',', help_heading = "Rule selection")]
    ignore: Vec<RuleSelector>,
    /// Add to the selected rules.
    #[arg(long, value_delimiter = ',', help_heading = "Rule selection")]
    extend_select: Vec<RuleSelector>,
    /// Limit automatic fixes to matching rules.
    #[arg(long, value_delimiter = ',', help_heading = "Rule selection")]
    fixable: Option<Vec<RuleSelector>>,
    /// Allow additional rules to be fixed.
    #[arg(long, value_delimiter = ',', help_heading = "Rule selection")]
    extend_fixable: Vec<RuleSelector>,
    /// Report matching rules without fixes.
    #[arg(long, value_delimiter = ',', help_heading = "Rule selection")]
    unfixable: Vec<RuleSelector>,
    /// Disable rules on matching files.
    #[arg(long, value_delimiter = ',', value_name = "PATTERN:CODE")]
    per_file_ignores: Option<Vec<String>>,
    /// Add per-file ignores to those already configured.
    #[arg(long, value_delimiter = ',', value_name = "PATTERN:CODE")]
    extend_per_file_ignores: Vec<String>,
}

#[derive(Debug, Clone, clap::Args)]
#[expect(clippy::struct_excessive_bools)]
pub(crate) struct CheckArguments {
    /// Files or directories to check, or `-` to read from stdin [default: .]
    pub(crate) files: Vec<PathBuf>,
    /// Show proposed fixes without writing. Implies --fix-only.
    #[arg(long, conflicts_with = "show_fixes")]
    pub(crate) diff: bool,
    /// Use this filename for standard input.
    #[arg(long)]
    pub(crate) stdin_filename: Option<PathBuf>,
    /// Ignore noqa comments.
    #[arg(long)]
    pub(crate) ignore_noqa: bool,
    /// Always return success for lint violations.
    #[arg(short, long, conflicts_with = "exit_non_zero_on_fix")]
    pub(crate) exit_zero: bool,
    /// Exit with status 1 when fixes were applied.
    #[arg(long)]
    pub(crate) exit_non_zero_on_fix: bool,
    /// List matching files without checking them.
    #[arg(long, conflicts_with_all=["show_settings","fix","diff","fix_only"])]
    pub(crate) show_files: bool,
    /// Show the settings for the first matching file.
    #[arg(long,conflicts_with_all=["fix","diff","fix_only"])]
    pub(crate) show_settings: bool,
}

#[derive(Clone, Debug, clap::Parser)]
pub struct FormatCommand {
    #[command(flatten)]
    cli: FormatArguments,
    #[command(flatten)]
    files: FileSelection,
    /// Set the preferred line width [default: 88].
    #[arg(long)]
    line_length: Option<NonZeroU16>,
}

#[derive(Clone, Debug, clap::Args)]
pub(crate) struct FormatArguments {
    /// Files or directories to format, or `-` to read from stdin [default: .]
    pub(crate) files: Vec<PathBuf>,
    /// Check formatting without writing.
    #[arg(long)]
    pub(crate) check: bool,
    /// Show a unified diff without writing.
    #[arg(long)]
    pub(crate) diff: bool,
    /// Use this filename for standard input.
    #[arg(long)]
    pub(crate) stdin_filename: Option<PathBuf>,
    /// Exit with status 1 when files were reformatted.
    #[arg(long, alias = "exit-non-zero-on-fix")]
    pub(crate) exit_non_zero_on_format: bool,
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum HelpFormat {
    Text,
    Json,
}

pub(crate) struct ConfigArguments {
    pub(crate) isolated: bool,
    pub(crate) config_file: Option<PathBuf>,
    pub(crate) quiet: bool,
    overrides: Configuration,
}

impl ConfigArguments {
    fn from_cli_arguments(
        global: GlobalConfigArgs,
        files: FileSelection,
        mut flags: Options,
    ) -> Result<Self> {
        let cwd = std::env::current_dir()?;
        let mut config_file = None;
        let mut overrides = Configuration::default();
        for arg in global.config {
            let path = PathBuf::from(&arg);
            if path.is_file() || !arg.contains('=') {
                ensure!(
                    !global.isolated,
                    "Cannot use a configuration file with --isolated"
                );
                ensure!(
                    config_file.is_none(),
                    "Cannot specify more than one configuration file"
                );
                config_file = Some(path);
            } else {
                let options: Options = toml::from_str(&arg).context("Invalid --config override")?;
                ensure!(
                    options.extend.is_none(),
                    "Cannot override extend on the command line"
                );
                overrides = overrides.combine(Configuration::from_options(options, &cwd)?);
            }
        }
        flags.exclude = files.exclude;
        flags.extend_exclude = files.extend_exclude;
        flags.force_exclude = resolve_bool_arg(files.force_exclude, files.no_force_exclude);
        flags.respect_gitignore =
            resolve_bool_arg(files.respect_gitignore, files.no_respect_gitignore);
        let overrides = Configuration::from_options(flags, &cwd)?.combine(overrides);
        Ok(Self {
            isolated: global.isolated,
            config_file,
            quiet: global.quiet,
            overrides,
        })
    }
}

impl ConfigurationTransformer for ConfigArguments {
    fn transform(&self, config: Configuration) -> Configuration {
        self.overrides.clone().combine(config)
    }
}

fn resolve_bool_arg(yes: bool, no: bool) -> Option<bool> {
    (yes || no).then_some(yes)
}

fn per_file_ignores(values: Vec<String>) -> Result<PerFileIgnores> {
    let mut result = PerFileIgnores::new();
    for value in values {
        let (pattern, code) = value.rsplit_once(':').context("Expected PATTERN:CODE")?;
        result
            .entry(pattern.to_owned())
            .or_default()
            .push(code.parse().map_err(anyhow::Error::msg)?);
    }
    Ok(result)
}

impl CheckCommand {
    pub(crate) fn partition(
        self,
        global: GlobalConfigArgs,
    ) -> Result<(CheckArguments, ConfigArguments)> {
        let flags = Options {
            fix: resolve_bool_arg(self.fix, self.no_fix),
            fix_only: resolve_bool_arg(self.fix_only, self.no_fix_only),
            unsafe_fixes: resolve_bool_arg(self.unsafe_fixes, self.no_unsafe_fixes),
            show_fixes: resolve_bool_arg(self.show_fixes, self.no_show_fixes),
            output_format: self.output_format,
            lint: LintOptions {
                select: self.select,
                ignore: self.ignore,
                extend_select: self.extend_select,
                fixable: self.fixable,
                unfixable: self.unfixable,
                extend_fixable: self.extend_fixable,
                per_file_ignores: self.per_file_ignores.map(per_file_ignores).transpose()?,
                extend_per_file_ignores: per_file_ignores(self.extend_per_file_ignores)?,
                ..LintOptions::default()
            },
            ..Options::default()
        };
        Ok((
            self.cli,
            ConfigArguments::from_cli_arguments(global, self.files, flags)?,
        ))
    }
}

impl FormatCommand {
    pub(crate) fn partition(
        self,
        global: GlobalConfigArgs,
    ) -> Result<(FormatArguments, ConfigArguments)> {
        let flags = Options {
            line_length: self.line_length.map(Into::into),
            ..Options::default()
        };
        Ok((
            self.cli,
            ConfigArguments::from_cli_arguments(global, self.files, flags)?,
        ))
    }
}
