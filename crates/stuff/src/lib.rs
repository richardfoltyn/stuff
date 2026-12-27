use std::process::ExitCode;

use anyhow::{Result, bail};

use crate::args::{Args, Command};

pub mod args;
mod commands;
mod version;

#[derive(Copy, Clone)]
pub enum ExitStatus {
    Success,
    Failure,
    Error,
}

impl From<ExitStatus> for ExitCode {
    fn from(status: ExitStatus) -> Self {
        match status {
            ExitStatus::Success => ExitCode::from(0),
            ExitStatus::Failure => ExitCode::from(1),
            ExitStatus::Error => ExitCode::from(2),
        }
    }
}

/// # Errors
/// Returns an error if the requested command fails.
pub fn run(args: Args) -> Result<ExitStatus> {
    run_command(args)
}

/// # Errors
/// Returns an error if the requested command fails.
pub fn run_command(
    Args {
        command,
        global_options: _global_options,
    }: Args,
) -> Result<ExitStatus> {
    match command {
        Command::Version { output_format } => {
            commands::version::version(output_format)?;
            Ok(ExitStatus::Success)
        }
        Command::Check(_) => bail!("The Stata checker is under development"),
        Command::Format(_) => bail!("The Stata formatter is under development"),
    }
}
