use std::{
    borrow::Cow,
    path::{Component, Path, PathBuf},
};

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

/// Compare project keys and globs without a Windows verbatim prefix. Retain the
/// original path for I/O, where long paths and reserved names need the prefix.
#[must_use]
pub fn path_for_match(path: &Path) -> Cow<'_, Path> {
    #[cfg(windows)]
    {
        use std::path::Prefix;

        let mut components = path.components();
        if let Some(Component::Prefix(prefix)) = components.next() {
            let mut normal = match prefix.kind() {
                Prefix::VerbatimDisk(drive) => PathBuf::from(format!("{}:", char::from(drive))),
                Prefix::VerbatimUNC(server, share) => Path::new(r"\\").join(server).join(share),
                _ => return Cow::Borrowed(path),
            };
            normal.push(components.as_path());
            return Cow::Owned(normal);
        }
    }
    Cow::Borrowed(path)
}

/// Compare an absolute path with its canonical target without resolving links.
#[must_use]
pub fn matches_target(path: &Path, target: &Path) -> bool {
    path == target || path_for_match(path) == path_for_match(target)
}

#[cfg(windows)]
#[test]
fn canonical_prefix_does_not_create_an_alias() {
    let local = Path::new(r"\\?\C:\src\file.do");
    assert!(matches_target(Path::new("C:/src/file.do"), local));
    assert!(matches_target(local, Path::new("C:/src/file.do")));
    assert!(matches_target(local, local));
    assert!(!matches_target(Path::new("D:/src/file.do"), local));
    assert!(!matches_target(Path::new("C:/link/file.do"), local));

    let network = Path::new(r"\\?\UNC\server\share\file.do");
    assert!(matches_target(
        network,
        Path::new(r"\\server\share\file.do")
    ));
    assert!(matches_target(
        Path::new(r"\\server\share\file.do"),
        network
    ));
    assert!(!matches_target(
        Path::new(r"\\server\other\file.do"),
        network
    ));
}
