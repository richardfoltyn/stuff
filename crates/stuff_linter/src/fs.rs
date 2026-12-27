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
