use std::{
    io::{self, Read, Write},
    path::Path,
};
use stuff_linter::settings::types::FilePattern;
use stuff_workspace::resolver::{ResolvedFile, Resolver, RootProject, project_file_at_path};

pub(crate) fn read_from_stdin() -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    io::stdin().lock().read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub(crate) fn parrot_stdin() -> io::Result<()> {
    io::stdout().lock().write_all(&read_from_stdin()?)
}

pub(crate) fn excluded(path: Option<&Path>, root: &RootProject, patterns: &[FilePattern]) -> bool {
    path.is_some_and(|path| {
        !project_file_at_path(path, &Resolver::new(root))
            || ResolvedFile::Root(path.to_owned()).excluded(&root.project.settings, patterns)
    })
}
