use crate::{
    args::ConfigArguments,
    cache::PackageCacheMap,
    diagnostics::{Diagnostics, lint_path},
};
use anyhow::Result;
use rayon::prelude::*;
use std::path::PathBuf;
use stuff_linter::settings::flags::{FixMode, Noqa};
use stuff_workspace::resolver::{RootProject, project_files_in_path};

pub(crate) fn check(
    paths: &[PathBuf],
    root: &RootProject,
    config: &ConfigArguments,
    noqa: Noqa,
    mode: FixMode,
) -> Result<Vec<Diagnostics>> {
    let (mut files, resolver) = project_files_in_path(paths, root, config)?;
    config.report_discovery(files.len());
    files.retain(|file| !file.excluded_for(&resolver, |settings| &settings.linter.exclude));
    let caches = PackageCacheMap::init(&files, &resolver, config);
    let unsafe_fixes = root.project.settings.unsafe_fixes;
    let results: Vec<_> = files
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
        .collect();
    caches.persist();
    results.into_iter().collect()
}
