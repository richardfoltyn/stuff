use crate::args::ConfigArguments;
use std::{
    io::{self, Read, Write},
    path::Path,
};
use stuff_linter::{
    fs::{matches_target, normalize_path},
    settings::types::FilePattern,
};
use stuff_workspace::{
    Settings,
    resolver::{ResolvedFile, Resolver, RootProject, StuffDiscoveryStrategy, project_file_at_path},
};

pub(crate) fn read_from_stdin() -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    io::stdin().lock().read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub(crate) fn parrot_stdin() -> io::Result<()> {
    io::stdout().lock().write_all(&read_from_stdin()?)
}

/// Keep the invocation settings from the lexical stdin name. For real
/// aliases, discover both names just as a file invocation from the cwd would.
/// Otherwise the lexical project can leak onto an unconfigured target.
pub(crate) fn discovery_root(
    path: Option<&Path>,
    root: &RootProject,
    config: &ConfigArguments,
) -> anyhow::Result<Option<RootProject>> {
    if root.strategy == StuffDiscoveryStrategy::Hierarchical
        && let Some(path) = path
        && let Ok(target) = path.canonicalize()
        && !matches_target(&normalize_path(path), &target)
    {
        return crate::resolve::resolve(config, None).map(Some);
    }
    Ok(None)
}

pub(crate) fn resolve_stdin(
    path: Option<&Path>,
    resolver: &mut Resolver,
    config: &ConfigArguments,
    exclude: fn(&Settings) -> &[FilePattern],
) -> anyhow::Result<Option<ResolvedFile>> {
    let Some(path) = path else {
        return Ok(Some(ResolvedFile::Root("-".into())));
    };
    Ok(project_file_at_path(path, resolver, config)?
        .filter(|file| !file.excluded_for(resolver, exclude)))
}
