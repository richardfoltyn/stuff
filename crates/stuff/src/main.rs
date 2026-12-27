use std::io::Write;
use std::process::ExitCode;

use anyhow::Context;
use clap::Parser;

use stuff::args::Args;
use stuff::{ExitStatus, run};

fn main() -> ExitCode {
    let args = match ruff_command_line::expand_args(wild::args_os())
        .context("Failed to read CLI arguments from files")
    {
        Ok(args) => args,
        Err(err) => return report_error(&err),
    };

    match run(Args::parse_from(args)) {
        Ok(code) => code.into(),
        Err(err) => report_error(&err),
    }
}

fn report_error(err: &anyhow::Error) -> ExitCode {
    for cause in err.chain() {
        if let Some(ioerr) = cause.downcast_ref::<std::io::Error>()
            && ioerr.kind() == std::io::ErrorKind::BrokenPipe
        {
            return ExitCode::SUCCESS;
        }
    }

    let mut stderr = std::io::stderr().lock();
    writeln!(stderr, "stuff failed").ok();
    for cause in err.chain() {
        writeln!(stderr, "  Cause: {cause}").ok();
    }
    ExitStatus::Error.into()
}
