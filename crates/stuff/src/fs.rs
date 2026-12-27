use anyhow::{Context, Result, ensure};
use similar::TextDiff;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

pub(crate) fn relativize_path(path: &Path) -> String {
    let cwd = std::env::current_dir().unwrap_or_default();
    path.strip_prefix(cwd).unwrap_or(path).display().to_string()
}

pub(crate) fn diff(original: &str, modified: &str, path: Option<&Path>) -> String {
    let diff = TextDiff::from_lines(original, modified);
    let mut unified = diff.unified_diff();
    if let Some(path) = path {
        let name = relativize_path(path);
        unified.header(&name, &name);
    }
    format!("{unified}\n")
}

/// Stage beside the source so an interrupted or failed write cannot truncate it.
pub(crate) fn write_if_unchanged(path: &Path, original: &str, modified: &str) -> Result<()> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let permissions = fs::metadata(path)?.permissions();
    ensure!(
        !permissions.readonly(),
        "Read-only file: {}",
        path.display()
    );
    OpenOptions::new().write(true).open(path)?;
    let temp = path.with_file_name(format!(
        ".stuff-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = fs::File::create_new(&temp)?;
    let result: Result<()> = (|| {
        file.set_permissions(permissions)?;
        file.write_all(modified.as_bytes())?;
        file.flush()?;
        drop(file);
        ensure!(
            fs::read(path)? == original.as_bytes(),
            "File changed during processing"
        );
        fs::rename(&temp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result.with_context(|| format!("Failed to update {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_intervening_edit() {
        let path = std::env::temp_dir().join(format!("stuff-conflict-{}", std::process::id()));
        fs::write(&path, "external").unwrap();
        assert!(write_if_unchanged(&path, "before", "after").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "external");
        fs::remove_file(path).unwrap();
    }
}
