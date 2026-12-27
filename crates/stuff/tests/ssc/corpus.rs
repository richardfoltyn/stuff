//! Shared inventory for the pinned SSC files and the CLI workflow.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
};

#[derive(Deserialize)]
struct Manifest {
    hot: BTreeMap<String, Vec<String>>,
    package: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    role: String,
    dependencies: Vec<String>,
    #[serde(default)]
    holdout: bool,
    file: Vec<File>,
}

#[derive(Deserialize)]
struct File {
    path: Option<String>,
    install: PathBuf,
    sha256: String,
    role: String,
    #[serde(default)]
    baseline: bool,
    #[serde(default)]
    local: bool,
}

pub(crate) struct Source {
    pub path: PathBuf,
    pub baseline: bool,
    pub holdout: bool,
}

pub(crate) fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ssc")
}

// SSC records may list the same file twice (e.g. reghdfe.mata) or reference
// another archive letter with ../. The package owns one copy of each file.
fn check_distribution(package: &Package, record_path: &Path, record: &str) {
    if package.role == "source-only" {
        return;
    }
    let mut published = BTreeSet::new();
    let dir = record_path.parent().unwrap();
    for line in record.lines() {
        let mut fields = line.split_whitespace();
        if matches!(fields.next(), Some("f" | "F")) {
            let item = fields.next().unwrap();
            let path = match item.strip_prefix("../") {
                Some(other) => dir.parent().unwrap().join(other),
                None => dir.join(item),
            };
            published.insert(path);
        }
    }
    let pinned: BTreeSet<_> = package
        .file
        .iter()
        .filter(|f| !matches!(f.role.as_str(), "record" | "notice"))
        .map(|f| PathBuf::from(f.path.as_ref().unwrap()))
        .collect();
    assert_eq!(published, pinned, "distribution of {}", package.name);
}

fn check_package(package: &Package, files: &mut BTreeSet<PathBuf>, sources: &mut Vec<Source>) {
    let dir = Path::new(&package.name);
    assert_eq!(dir.file_name(), Some(dir.as_os_str()));
    let mut installs = BTreeSet::new();
    let mut record = None;
    for file in &package.file {
        assert!(
            file.install
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
        );
        let path = dir.join(&file.install);
        assert!(
            installs.insert(&file.install),
            "duplicate {}",
            path.display()
        );
        assert_eq!(file.sha256.len(), 64, "{}", path.display());
        assert!(file.sha256.bytes().all(|b| b.is_ascii_hexdigit()));
        if file.role != "notice" {
            let upstream = Path::new(file.path.as_ref().unwrap());
            assert_eq!(
                upstream.file_name(),
                file.install.file_name(),
                "{}",
                path.display()
            );
        }
        let source = matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("ado" | "do")
        );
        assert_eq!(
            source,
            matches!(file.role.as_str(), "source" | "example"),
            "{}",
            path.display()
        );
        assert!(!file.baseline || source);
        if file.local {
            assert!(matches!(file.role.as_str(), "archive" | "runtime" | "data"));
            continue;
        }
        let bytes =
            fs::read(root().join(&path)).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(
            format!("{:x}", Sha256::digest(&bytes)),
            file.sha256,
            "{}",
            path.display()
        );
        if file.role == "record" {
            assert!(
                record.is_none(),
                "multiple package records in {}",
                dir.display()
            );
            let upstream = Path::new(file.path.as_ref().unwrap());
            record = Some((upstream, String::from_utf8(bytes).unwrap()));
        }
        files.insert(path.clone());
        if source {
            sources.push(Source {
                path,
                baseline: file.baseline,
                holdout: package.holdout,
            });
        }
    }
    let (path, data) = record.expect("package without .pkg metadata");
    check_distribution(package, path, &data);
}

/// Validate the inventory before copying any source into a CLI test.
pub(crate) fn sources() -> Vec<Source> {
    let manifest: Manifest =
        toml::from_str(&fs::read_to_string(root().join("manifest.toml")).unwrap()).unwrap();
    let packages: BTreeMap<_, _> = manifest.package.iter().map(|p| (&p.name, p)).collect();
    assert_eq!(packages.len(), manifest.package.len(), "duplicate package");
    for ranking in manifest.hot.values() {
        assert_eq!(ranking.iter().collect::<BTreeSet<_>>().len(), 10);
        for name in ranking {
            assert_eq!(packages[name].role, "primary");
        }
    }
    let mut files = BTreeSet::new();
    let mut sources = Vec::new();
    for package in &manifest.package {
        for dep in &package.dependencies {
            assert!(packages.contains_key(dep), "missing dependency {dep}");
        }
        check_package(package, &mut files, &mut sources);
    }
    let base = root();
    for entry in walkdir::WalkDir::new(&base) {
        let entry = entry.unwrap();
        if entry.file_type().is_dir() {
            continue;
        }
        let path = entry.path().strip_prefix(&base).unwrap();
        if matches!(path.to_str(), Some("manifest.toml" | "expectations.toml")) {
            continue;
        }
        assert!(
            entry.file_type().is_file() && files.remove(path),
            "unexpected {}",
            path.display()
        );
    }
    assert!(files.is_empty(), "missing files {files:?}");
    sources
}
