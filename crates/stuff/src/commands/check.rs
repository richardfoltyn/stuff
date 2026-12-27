use crate::{
    args::ConfigArguments,
    cache::PackageCacheMap,
    diagnostics::{Diagnostics, lint_path},
};
use rayon::prelude::*;
use stuff_linter::settings::flags::{FixMode, Noqa};
use stuff_workspace::resolver::{ProjectFiles, RootProject};

pub(crate) fn check(
    project: ProjectFiles<'_>,
    root: &RootProject,
    config: &ConfigArguments,
    noqa: Noqa,
    mode: FixMode,
) -> Vec<Diagnostics> {
    let ProjectFiles {
        mut files,
        resolver,
        errors,
    } = project;
    config.report_discovery(files.len() + errors.len());
    files.retain(|file| !file.excluded_for(&resolver, |settings| &settings.linter.exclude));
    let caches = PackageCacheMap::init(&files, &resolver, config);
    let unsafe_fixes = root.project.settings.unsafe_fixes;
    let mut results: Vec<_> = files
        .par_iter()
        .map(|file| {
            super::catch_panic(|| {
                lint_path(
                    file,
                    caches.get(resolver.resolve(file.path())),
                    &file.linter_settings(&resolver),
                    noqa,
                    mode,
                    unsafe_fixes,
                )
            })
            .flatten()
            .unwrap_or_else(|error| Diagnostics::internal_error(file.path().to_owned(), &error))
        })
        .collect();
    caches.persist();
    if !errors.is_empty() {
        results.extend(
            errors
                .into_iter()
                .map(|(path, message)| Diagnostics::io_error(path, message)),
        );
        results.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panicking_file_does_not_cancel_other_workers() {
        let results: Vec<_> = (0..3)
            .into_par_iter()
            .map(|index| {
                crate::commands::catch_panic(|| {
                    assert_ne!(index, 1, "invalid state");
                    index
                })
            })
            .collect();
        assert_eq!(results[0].as_ref().unwrap(), &0);
        assert!(
            results[1]
                .as_ref()
                .unwrap_err()
                .to_string()
                .contains("invalid state")
        );
        assert_eq!(results[2].as_ref().unwrap(), &2);
    }
}
