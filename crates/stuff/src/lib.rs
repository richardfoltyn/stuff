use std::process::ExitCode;

use crate::args::{Args, CheckCommand, Command, FormatCommand, GlobalConfigArgs};
use anyhow::{Result, ensure};
use std::{
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
};
use stuff_linter::{
    fs::normalize_path,
    logging::LogLevel,
    settings::flags::{FixMode, Noqa},
};

pub mod args;
mod cache;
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
        Command::Rule {
            rule,
            output_format,
            ..
        } => {
            commands::rule::rule(rule.as_deref(), output_format)?;
            Ok(ExitStatus::Success)
        }
        Command::Config {
            option,
            output_format,
        } => {
            commands::config::config(option.as_deref(), output_format)?;
            Ok(ExitStatus::Success)
        }
        Command::Linter { output_format } => {
            commands::linter::linter(output_format)?;
            Ok(ExitStatus::Success)
        }
        Command::Clean => {
            commands::clean::clean(global_options.log_level())?;
            Ok(ExitStatus::Success)
        }
        Command::Version { output_format } => {
            commands::version::version(output_format)?;
            Ok(ExitStatus::Success)
        }
        Command::Check(args) => check(*args, global_options),
        Command::Format(args) => format(args, global_options),
    }
}

fn is_stdin(
    files: &mut Vec<PathBuf>,
    filename: &mut Option<PathBuf>,
    level: LogLevel,
) -> Result<bool> {
    if let Some(path) = filename {
        *path = normalize_path(&std::path::absolute(&path)?);
        if level >= LogLevel::Default
            && let Some(file) = files.iter().find(|file| file.as_path() != Path::new("-"))
        {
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
    let stdin = is_stdin(&mut cli.files, &mut cli.stdin_filename, config.log_level)?;
    let root = resolve::resolve(&config, cli.stdin_filename.as_deref())?;
    if stdin {
        commands::format_stdin::format_stdin(&cli, &config, &root)
    } else {
        commands::format::format(&cli, &config, &root)
    }
}

fn output_writer(cli: &args::CheckArguments) -> Result<Box<dyn Write>> {
    Ok(if let Some(path) = &cli.output_file {
        if path.is_file() {
            // Creating an output file truncates it immediately. Catch aliases
            // of source files before the resolver or linter reads their bytes.
            let target = path.canonicalize()?;
            let source = matches!(
                target.extension().and_then(|ext| ext.to_str()),
                Some("do" | "ado")
            );
            for input in cli.files.iter().chain(&cli.stdin_filename) {
                if let Ok(input) = input.canonicalize() {
                    ensure!(
                        target != input && !(source && target.starts_with(input)),
                        "Output file would overwrite an input: {}",
                        path.display()
                    );
                }
            }
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Box::new(BufWriter::new(std::fs::File::create(path)?))
    } else {
        Box::new(BufWriter::new(io::stdout()))
    })
}

fn check(args: CheckCommand, global: GlobalConfigArgs) -> Result<ExitStatus> {
    let (mut cli, config) = args.partition(global)?;
    let stdin = is_stdin(&mut cli.files, &mut cli.stdin_filename, config.log_level)?;
    let root = resolve::resolve(&config, cli.stdin_filename.as_deref())?;
    let mut writer = output_writer(&cli)?;
    if cli.show_files || cli.show_settings {
        ensure!(!stdin, "Cannot list files or settings on stdin");

        if cli.show_files {
            commands::show_files::show_files(&cli.files, &root, &config, &mut writer)?;
        } else {
            commands::show_settings::show_settings(&cli.files, &root, &config, &mut writer)?;
        }
        writer.flush()?;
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
    if let Some(reason) = &cli.add_noqa {
        ensure!(!stdin, "Cannot add noqa directives to standard input");
        ensure!(
            !reason.contains(['\n', '\r']),
            "--add-noqa <reason> cannot contain newline characters"
        );
        if mode != FixMode::Generate && config.log_level >= LogLevel::Default {
            eprintln!("warning: --fix is incompatible with --add-noqa.");
        }
        commands::add_noqa::add_noqa(&cli.files, &root, &config, reason)?;
        return Ok(ExitStatus::Success);
    }
    let files = if stdin {
        commands::check_stdin::check_stdin(cli.stdin_filename.as_deref(), &root, noqa, mode)?
    } else {
        commands::check::check(&cli.files, &root, &config, noqa, mode)?
    };

    for patch in files.iter().filter_map(|file| file.diff.as_ref()) {
        printer::write_diff(
            &mut io::stdout().lock(),
            patch,
            config.color && cli.output_file.is_none(),
        )?;
    }
    let printer = printer::Printer {
        settings,
        mode,
        level: config.log_level,
        color: config.color && cli.output_file.is_none(),
    };
    if stdin && mode != FixMode::Generate {
        writer = Box::new(io::stderr());
    }
    if cli.statistics {
        printer.write_statistics(&files, &mut writer)?;
    } else {
        printer.write_once(&files, &mut writer)?;
    }
    writer.flush()?;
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
