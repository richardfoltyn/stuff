use std::path::{Component, Path, PathBuf};

/// Normalize an absolute path without consulting the filesystem. Patterns and
/// stdin filenames may contain wildcards or refer to files that do not exist.
#[must_use]
pub fn normalize_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

/// Compare an absolute path with its canonical target without resolving links.
/// Windows adds a verbatim prefix during canonicalization, even for ordinary
/// files. Only that prefix may differ without introducing an alias.
#[must_use]
pub fn matches_target(path: &Path, target: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::path::Prefix;

        let mut requested = path.components();
        let mut resolved = target.components();
        if let (Some(Component::Prefix(name)), Some(Component::Prefix(actual))) =
            (requested.next(), resolved.next())
        {
            let prefix = match actual.kind() {
                Prefix::VerbatimDisk(drive) => Prefix::Disk(drive),
                Prefix::VerbatimUNC(server, share) => Prefix::UNC(server, share),
                other => other,
            };
            if name.kind() == prefix {
                return requested.eq(resolved);
            }
        }
    }
    path == target
}

#[cfg(windows)]
#[test]
fn canonical_prefix_does_not_create_an_alias() {
    let local = Path::new(r"\\?\C:\src\file.do");
    assert!(matches_target(Path::new("C:/src/file.do"), local));
    assert!(matches_target(local, local));
    assert!(!matches_target(Path::new("D:/src/file.do"), local));
    assert!(!matches_target(Path::new("C:/link/file.do"), local));

    let network = Path::new(r"\\?\UNC\server\share\file.do");
    assert!(matches_target(
        Path::new(r"\\server\share\file.do"),
        network
    ));
    assert!(!matches_target(
        Path::new(r"\\server\other\file.do"),
        network
    ));
}
