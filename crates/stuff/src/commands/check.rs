use crate::{
    args::ConfigArguments,
    cache::PackageCacheMap,
    diagnostics::{Diagnostics, lint_path},
};
use anyhow::Result;
use rayon::prelude::*;
use stuff_linter::settings::flags::{FixMode, Noqa};
use stuff_workspace::resolver::{ProjectFiles, RootProject};

pub(crate) fn check(
    project: ProjectFiles<'_>,
    root: &RootProject,
    config: &ConfigArguments,
    noqa: Noqa,
    mode: FixMode,
) -> Result<Vec<Diagnostics>> {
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
            lint_path(
                file,
                caches.get(resolver.resolve(file.path())),
                &file.linter_settings(&resolver),
                noqa,
                mode,
                unsafe_fixes,
            )
        })
        .collect::<Result<_>>()?;
    caches.persist();
    if !errors.is_empty() {
        results.extend(
            errors
                .into_iter()
                .map(|(path, message)| Diagnostics::io_error(path, message)),
        );
        results.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    }
    Ok(results)
}
