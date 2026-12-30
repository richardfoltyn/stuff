use std::process::ExitCode;

use crate::args::{
    Args, CheckArguments, CheckCommand, Command, ConfigArguments, FormatCommand, GlobalConfigArgs,
    SkillsCommand,
};
use anyhow::{Result, ensure};
use std::{
    io::{self, BufWriter, Seek, Write},
    path::{Path, PathBuf},
};
use stuff_linter::{
    logging::LogLevel,
    settings::flags::{FixMode, Noqa},
};
use stuff_workspace::resolver::{ProjectFiles, RootProject, project_files_in_path};

pub mod args;
mod cache;
mod commands;
mod diagnostics;
mod fs;
mod printer;
pub mod resolve;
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
        Command::Skills(SkillsCommand::Get) => {
            commands::skills::get()?;
            Ok(ExitStatus::Success)
        }
        Command::Skills(SkillsCommand::Install(args)) => {
            commands::skills::install(args, global_options.log_level())?;
            Ok(ExitStatus::Success)
        }
        Command::Version { output_format } => {
            commands::version::version(output_format)?;
            Ok(ExitStatus::Success)
        }
        Command::Check(args) => check(*args, global_options),
        Command::Format(args) => format(args, global_options),
        Command::Server(args) => commands::server::run_server(args.resolve_workspace_trust()),
    }
}

fn is_stdin(
    files: &mut Vec<PathBuf>,
    filename: &mut Option<PathBuf>,
    level: LogLevel,
) -> Result<bool> {
    if let Some(path) = filename {
        *path = std::path::absolute(&path)?;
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

/// Run a lint command with the global invocation options.
///
/// # Errors
/// Returns an error for invalid settings, input discovery or reporting failures.
pub fn check(args: CheckCommand, global: GlobalConfigArgs) -> Result<ExitStatus> {
    let (mut cli, config) = args.partition(global)?;
    let stdin = is_stdin(&mut cli.files, &mut cli.stdin_filename, config.log_level)?;
    let root = resolve::resolve(&config, cli.stdin_filename.as_deref())?;
    if let Some(reason) = &cli.add_noqa {
        ensure!(!stdin, "Cannot add noqa directives to standard input");
        ensure!(
            !reason.contains(['\n', '\r']),
            "--add-noqa <reason> cannot contain newline characters"
        );
    }
    let project = if stdin {
        ensure!(
            !cli.show_files && !cli.show_settings,
            "Cannot list files or settings on stdin"
        );
        None
    } else {
        Some(project_files_in_path(&cli.files, &root, &config)?)
    };

    // --add-noqa only writes status and warnings to stderr.
    if let Some(path) = &cli.output_file
        && cli.add_noqa.is_none()
    {
        let inputs = cli
            .files
            .iter()
            .chain(&cli.stdin_filename)
            .map(PathBuf::as_path);
        let files = project.as_ref().map_or(&[][..], |p| p.files.as_slice());
        let mut report = fs::open_report(path, inputs, files, stdin)?;
        let mut writer = BufWriter::new(&mut report);
        let status = run_check(&cli, &config, &root, project, &mut writer)?;
        writer.flush()?;
        // Drop the tail of a prior report only after the new output succeeds.
        // Devices such as /dev/null do not support truncation.
        if writer.get_ref().metadata()?.is_file() {
            let size = writer.stream_position()?;
            writer.get_ref().set_len(size)?;
        }
        return Ok(status);
    }
    let mut stdout = BufWriter::new(io::stdout());
    let status = run_check(&cli, &config, &root, project, &mut stdout)?;
    stdout.flush()?;
    Ok(status)
}

fn run_check(
    cli: &CheckArguments,
    config: &ConfigArguments,
    root: &RootProject,
    project: Option<ProjectFiles<'_>>,
    writer: &mut dyn Write,
) -> Result<ExitStatus> {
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
    let stdin = project.is_none();
    let files = if let Some(project) = project {
        if cli.show_files {
            commands::show_files::show_files(project, config, writer)?;
            return Ok(ExitStatus::Success);
        }
        if cli.show_settings {
            commands::show_settings::show_settings(project, writer)?;
            return Ok(ExitStatus::Success);
        }
        if let Some(reason) = &cli.add_noqa {
            if mode != FixMode::Generate && config.log_level >= LogLevel::Default {
                eprintln!("warning: --fix is incompatible with --add-noqa.");
            }
            commands::add_noqa::add_noqa(project, config, reason)?;
            return Ok(ExitStatus::Success);
        }
        commands::check::check(project, root, config, noqa, mode)
    } else {
        commands::check_stdin::check_stdin(cli.stdin_filename.as_deref(), root, config, noqa, mode)?
    };

    let printer = printer::Printer {
        settings,
        mode,
        level: config.log_level,
        color: config.color && cli.output_file.is_none(),
    };
    if cli.diff && config.log_level > LogLevel::Silent {
        let mut stdout = io::stdout().lock();
        for patch in files.iter().filter_map(|file| file.diff.as_ref()) {
            printer::write_diff(&mut stdout, patch, printer.color)?;
        }
    }
    let mut stderr = io::stderr();
    let writer: &mut dyn Write = if cli.output_file.is_none() && stdin && mode != FixMode::Generate
    {
        &mut stderr
    } else {
        writer
    };
    if cli.statistics {
        printer.write_statistics(&files, writer)?;
    } else {
        printer.write_once(&files, writer)?;
    }
    writer.flush()?;
    if files.iter().any(|file| file.failed) {
        return Ok(ExitStatus::Error);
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
