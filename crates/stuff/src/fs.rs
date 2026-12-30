use anyhow::{Context, Result, ensure};
use similar::TextDiff;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};
use stuff_linter::fs::normalize_path;
use stuff_workspace::resolver::ResolvedFile;

pub(crate) fn relativize_path(path: &Path) -> String {
    let cwd = std::env::current_dir().unwrap_or_default();
    path.strip_prefix(cwd).unwrap_or(path).display().to_string()
}

/// Resolve symlinked parents even for a report or input that does not exist yet.
fn resolved_path(path: &Path) -> io::Result<PathBuf> {
    let path = std::path::absolute(path)?;
    for ancestor in path.ancestors() {
        match ancestor.canonicalize() {
            Ok(base) => {
                let suffix = path.strip_prefix(ancestor).expect("ancestor of path");
                return Ok(normalize_path(&base.join(suffix)));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound && !ancestor.is_symlink() => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::ErrorKind::NotFound.into())
}

#[cfg(unix)]
fn aliases_input<'a>(file: &fs::File, inputs: impl Iterator<Item = &'a Path>) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    let report = file.metadata()?;
    for input in inputs {
        let metadata = input.metadata()?;
        if metadata.dev() == report.dev() && metadata.ino() == report.ino() {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(not(unix))]
fn aliases_input<'a>(file: &fs::File, inputs: impl Iterator<Item = &'a Path>) -> io::Result<bool> {
    let report = same_file::Handle::from_file(file.try_clone()?)?;
    for input in inputs {
        if same_file::Handle::from_path(input)? == report {
            return Ok(true);
        }
    }
    Ok(false)
}

fn report_inputs(path: &Path, inputs: &[&Path]) -> Result<Vec<PathBuf>> {
    let target = resolved_path(path)?;
    let source = matches!(
        target.extension().and_then(|ext| ext.to_str()),
        Some("do" | "ado")
    );
    let conflict = || format!("Output file would overwrite an input: {}", path.display());
    let mut explicit = Vec::new();
    for input in inputs {
        let input = resolved_path(input)
            .or_else(|_| std::path::absolute(input).map(|p| normalize_path(&p)))?;
        ensure!(
            target != input && !((source || !input.exists()) && target.starts_with(&input)),
            "{}",
            conflict()
        );
        if input.is_file() {
            explicit.push(input);
        }
    }
    Ok(explicit)
}

/// Open without truncating. Check the actual file handle before running any
/// source edits, including when a differently named report is a hard link.
pub(crate) fn open_report<'a>(
    path: &Path,
    inputs: impl Iterator<Item = &'a Path>,
    files: &[ResolvedFile],
    stdin: bool,
) -> Result<fs::File> {
    let inputs: Vec<_> = inputs.filter(|p| *p != Path::new("-")).collect();
    if let Some(parent) = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty() && !p.is_dir())
    {
        // Avoid creating a missing input as a parent. Then resolve again, as
        // a missing component before `..` may have hidden a symlink.
        report_inputs(path, &inputs)?;
        fs::create_dir_all(parent)?;
    }
    let explicit = report_inputs(path, &inputs)?;
    let conflict = || format!("Output file would overwrite an input: {}", path.display());
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    if file.metadata()?.is_file() {
        // Shell redirection can supply a source without naming it in the CLI.
        if stdin {
            let report = same_file::Handle::from_file(file.try_clone()?)?;
            ensure!(report != same_file::Handle::stdin()?, "{}", conflict());
        }
        let inputs = explicit
            .iter()
            .map(PathBuf::as_path)
            .chain(files.iter().map(ResolvedFile::target));
        ensure!(!aliases_input(&file, inputs)?, "{}", conflict());
    }
    Ok(file)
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

/// Check the destination without truncating it, including on batch preflight.
pub(crate) fn check_writable(path: &Path) -> Result<fs::Permissions> {
    let permissions = fs::metadata(path)?.permissions();
    ensure!(
        !permissions.readonly(),
        "Read-only file: {}",
        path.display()
    );
    OpenOptions::new().write(true).open(path)?;
    Ok(permissions)
}

/// Stage beside the source so an interrupted or failed write cannot truncate it.
pub(crate) fn write_if_unchanged(
    path: &Path,
    original: impl AsRef<[u8]>,
    modified: &str,
) -> Result<()> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let permissions = check_writable(path)?;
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
            fs::read(path)? == original.as_ref(),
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
