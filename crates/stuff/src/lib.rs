use std::process::ExitCode;

use crate::args::{Args, CheckCommand, Command, FormatCommand, GlobalConfigArgs};
use anyhow::{Result, ensure};
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};
use stuff_linter::{
    fs::normalize_path,
    settings::flags::{FixMode, Noqa},
};

pub mod args;
mod commands;
mod diagnostics;
mod fs;
mod printer;
mod resolve;
mod stdin;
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
        global_options,
    }: Args,
) -> Result<ExitStatus> {
    match command {
        Command::Version { output_format } => {
            commands::version::version(output_format)?;
            Ok(ExitStatus::Success)
        }
        Command::Check(args) => check(*args, global_options),
        Command::Format(args) => format(args, global_options),
    }
}

fn is_stdin(files: &mut Vec<PathBuf>, filename: &mut Option<PathBuf>) -> Result<bool> {
    if let Some(path) = filename {
        *path = normalize_path(&std::path::absolute(&path)?);
        if let Some(file) = files.iter().find(|file| file.as_path() != Path::new("-")) {
            eprintln!(
                "warning: Ignoring file {} in favor of standard input.",
                file.display()
            );
        }
        return Ok(true);
    }
    if files.is_empty() {
        files.push(PathBuf::from("."));
    }
    if files.iter().any(|file| file == Path::new("-")) {
        ensure!(
            files.len() == 1,
            "Cannot combine standard input and file paths"
        );
        return Ok(true);
    }
    Ok(false)
}

fn format(args: FormatCommand, global: GlobalConfigArgs) -> Result<ExitStatus> {
    let (mut cli, config) = args.partition(global)?;
    let stdin = is_stdin(&mut cli.files, &mut cli.stdin_filename)?;
    let root = resolve::resolve(&config, cli.stdin_filename.as_deref())?;
    if stdin {
        commands::format_stdin::format_stdin(&cli, &root)
    } else {
        commands::format::format(&cli, &config, &root)
    }
}

fn check(args: CheckCommand, global: GlobalConfigArgs) -> Result<ExitStatus> {
    let (mut cli, config) = args.partition(global)?;
    let stdin = is_stdin(&mut cli.files, &mut cli.stdin_filename)?;
    let root = resolve::resolve(&config, cli.stdin_filename.as_deref())?;
    if cli.show_files || cli.show_settings {
        ensure!(!stdin, "Cannot list files or settings on stdin");
        let mut writer = io::stdout().lock();
        if cli.show_files {
            commands::show_files::show_files(&cli.files, &root, &config, &mut writer)?;
        } else {
            commands::show_settings::show_settings(&cli.files, &root, &config, &mut writer)?;
        }
        return Ok(ExitStatus::Success);
    }
    let settings = &root.project.settings;
    let mode = if cli.diff {
        FixMode::Diff
    } else if settings.fix || settings.fix_only {
        FixMode::Apply
    } else {
        FixMode::Generate
    };
    let noqa = if cli.ignore_noqa {
        Noqa::Disabled
    } else {
        Noqa::Enabled
    };
    let files = if stdin {
        commands::check_stdin::check_stdin(cli.stdin_filename.as_deref(), &root, noqa, mode)?
    } else {
        commands::check::check(&cli.files, &root, &config, noqa, mode)?
    };
    let mut stdout = io::stdout().lock();
    for patch in files.iter().filter_map(|file| file.diff.as_ref()) {
        write!(stdout, "{patch}")?;
    }
    let printer = printer::Printer {
        settings,
        mode,
        quiet: config.quiet,
    };
    if stdin && mode != FixMode::Generate {
        printer.write_once(&files, &mut io::stderr().lock())?;
    } else {
        printer.write_once(&files, &mut stdout)?;
    }
    let changed = files.iter().any(|file| !file.fixed.is_empty());
    let remaining = files.iter().any(|file| !file.inner.is_empty());
    let failed = if cli.diff {
        changed
    } else {
        (!settings.fix_only && remaining) || (cli.exit_non_zero_on_fix && changed)
    };
    Ok(if failed && !cli.exit_zero {
        ExitStatus::Failure
    } else {
        ExitStatus::Success
    })
}
