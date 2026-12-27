use std::path::PathBuf;

use clap::Parser;
use clap::builder::Styles;
use clap::builder::styling::{AnsiColor, Effects};

#[derive(Debug, Default, Clone, clap::Args)]
pub struct GlobalConfigArgs {}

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
    /// Run Stuff on the given files or directories.
    Check(CheckCommand),
    /// Run the Stuff formatter on the given files or directories.
    Format(FormatCommand),
    /// Display Stuff's version
    Version {
        #[arg(long, value_enum, default_value = "text")]
        output_format: HelpFormat,
    },
}

#[derive(Clone, Debug, clap::Parser)]
pub struct CheckCommand {
    #[clap(help = "List of files or directories to check, or `-` to read from stdin [default: .]")]
    files: Vec<PathBuf>,
}

#[derive(Clone, Debug, clap::Parser)]
pub struct FormatCommand {
    #[clap(
        help = "List of files or directories to format, or `-` to read from stdin [default: .]"
    )]
    files: Vec<PathBuf>,
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum HelpFormat {
    Text,
    Json,
}
