use crate::{
    args::ConfigArguments,
    fs::{relativize_path, write_if_unchanged},
};
use anyhow::{Context, Result};
use rayon::prelude::*;
use std::path::PathBuf;
use stuff_linter::{linter::add_suppressions_to_path, logging::LogLevel};
use stuff_workspace::resolver::{RootProject, project_files_in_path};

pub(crate) fn add_noqa(
    paths: &[PathBuf],
    root: &RootProject,
    config: &ConfigArguments,
    reason: &str,
) -> Result<()> {
    let (mut files, resolver) = project_files_in_path(paths, root, config)?;
    config.report_discovery(files.len());
    files.retain(|file| !file.excluded_for(&resolver, |settings| &settings.linter.exclude));
    let results: Vec<Result<_>> = files
        .par_iter()
        .map(|file| {
            let source = std::fs::read_to_string(file.target())?;
            let result = add_suppressions_to_path(
                file.path(),
                &source,
                &file.linter_settings(&resolver),
                reason,
            )?;
            if result.count > 0 {
                write_if_unchanged(file.target(), &source, &result.transformed)?;
            }
            Ok((result.count, result.skipped))
        })
        .collect();
    let mut total = 0;
    for (file, result) in files.iter().zip(results) {
        let path = relativize_path(file.path());
        let (count, skipped) =
            result.with_context(|| format!("Failed to add directives to {path}"))?;
        total += count;
        if config.log_level >= LogLevel::Default {
            for line in skipped {
                eprintln!(
                    "warning: Skipped {path}:{line} because a trailing noqa directive may be unsafe or ineffective."
                );
            }
        }
    }
    if total > 0 && config.log_level >= LogLevel::Default {
        let plural = if total == 1 { "" } else { "s" };
        eprintln!("Added {total} noqa directive{plural}.");
    }
    Ok(())
}
