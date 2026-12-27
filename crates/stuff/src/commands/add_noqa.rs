use crate::{
    args::ConfigArguments,
    fs::{check_writable, relativize_path, write_if_unchanged},
};
use anyhow::{Result, bail};
use rayon::prelude::*;
use stuff_linter::{linter::add_suppressions_to_path, logging::LogLevel};
use stuff_workspace::resolver::{ProjectFiles, ResolvedFile};

struct PendingEdit<'a> {
    file: &'a ResolvedFile,
    original: String,
    transformed: String,
    count: usize,
}

pub(crate) fn add_noqa(
    project: ProjectFiles<'_>,
    config: &ConfigArguments,
    reason: &str,
) -> Result<()> {
    let ProjectFiles {
        mut files,
        resolver,
        mut errors,
    } = project;
    if errors.is_empty() {
        config.report_discovery(files.len());
    }
    files.retain(|file| !file.excluded_for(&resolver, |settings| &settings.linter.exclude));
    // Validate the entire batch before changing any source. Only files with
    // new directives need write access or retained source buffers.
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
            let edit = if result.count > 0 {
                check_writable(file.target())?;
                Some(PendingEdit {
                    file,
                    original: source,
                    transformed: result.transformed,
                    count: result.count,
                })
            } else {
                None
            };
            Ok((edit, result.skipped))
        })
        .collect();
    let mut edits = Vec::new();
    for (file, result) in files.iter().zip(results) {
        let (edit, skipped) = match result {
            Ok(plan) => plan,
            Err(error) => {
                errors.insert(file.path().to_owned(), format!("{error:#}"));
                continue;
            }
        };
        edits.extend(edit);
        if !skipped.is_empty() && config.log_level >= LogLevel::Default {
            let path = relativize_path(file.path());
            for line in skipped {
                eprintln!(
                    "warning: Skipped {path}:{line} because a trailing noqa directive may be unsafe or ineffective."
                );
            }
        }
    }
    if !errors.is_empty() {
        let failures = errors
            .iter()
            .map(|(path, message)| format!("{}: {message}", relativize_path(path)))
            .collect::<Vec<_>>()
            .join("\n");
        bail!("Failed to add directives. No source files changed.\n{failures}");
    }
    let total = apply_edits(&edits)?;
    if total > 0 && config.log_level >= LogLevel::Default {
        let plural = if total == 1 { "" } else { "s" };
        eprintln!("Added {total} noqa directive{plural}.");
    }
    Ok(())
}

fn apply_edits(edits: &[PendingEdit]) -> Result<usize> {
    let writes: Vec<_> = edits
        .par_iter()
        .map(|edit| write_if_unchanged(edit.file.target(), &edit.original, &edit.transformed))
        .collect();
    // A concurrent edit or filesystem error can still prevent a replacement.
    // Report every outcome in discovery order, including successful writes.
    if writes.iter().any(Result::is_err) {
        let outcomes = edits
            .iter()
            .zip(writes)
            .map(|(edit, result)| {
                let path = relativize_path(edit.file.path());
                match result {
                    Ok(()) => format!("Updated {path}"),
                    Err(error) => format!("Failed to update {path}: {error:#}"),
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        bail!("Failed to write all suppression directives.\n{outcomes}");
    }
    Ok(edits.iter().map(|edit| edit.count).sum())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn reports_completed_writes_after_an_intervening_edit() {
        let dir = std::env::temp_dir().join(format!("stuff-suppress-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let files = ["a.do", "b.do"].map(|name| ResolvedFile::Root(dir.join(name)));
        let edits = files.each_ref().map(|file| PendingEdit {
            file,
            original: "sum x\n".into(),
            transformed: "sum x  // noqa: ABR001\n".into(),
            count: 1,
        });
        fs::write(files[0].target(), &edits[0].original).unwrap();
        fs::write(files[1].target(), "external change").unwrap();

        let report = apply_edits(&edits).unwrap_err().to_string();
        assert!(report.contains(&format!("Updated {}", relativize_path(files[0].path()))));
        assert!(report.contains(&format!(
            "Failed to update {}",
            relativize_path(files[1].path())
        )));
        assert!(report.contains("File changed during processing"));
        assert_eq!(
            fs::read_to_string(files[0].target()).unwrap(),
            edits[0].transformed
        );
        assert_eq!(
            fs::read_to_string(files[1].target()).unwrap(),
            "external change"
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
