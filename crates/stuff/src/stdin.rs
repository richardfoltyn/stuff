use crate::args::ConfigArguments;
use std::{
    io::{self, Read, Write},
    path::Path,
};
use stuff_linter::settings::types::FilePattern;
use stuff_workspace::{
    Settings,
    resolver::{ResolvedFile, Resolver, project_file_at_path},
};

pub(crate) fn read_from_stdin() -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    io::stdin().lock().read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub(crate) fn parrot_stdin() -> io::Result<()> {
    io::stdout().lock().write_all(&read_from_stdin()?)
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
