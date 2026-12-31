//! Keep each package and every dependency in its own directory, including
//! different generations that install identically named commands.
use super::{Case, Variant, cases::identifier, fixtures, root};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs,
    path::{Component, Path, PathBuf},
    process::Command,
};
use walkdir::WalkDir;

#[derive(Deserialize)]
pub(super) struct Manifest {
    package: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    role: String,
    #[serde(default, alias = "commit")]
    version: String,
    dependencies: Vec<String>,
    file: Vec<File>,
}

#[derive(Deserialize)]
pub(super) struct File {
    provenance: Option<String>,
    usage: Option<String>,
    install: PathBuf,
    sha256: String,
    role: String,
    #[serde(default)]
    local: bool,
}

pub(super) enum Input<'a> {
    Generator(PathBuf),
    Sysuse(&'a str),
    Cached(&'a File),
}

impl File {
    fn read(&self, base: &Path, path: &Path) -> Result<Vec<u8>> {
        ensure!(clean(path), "invalid install path {}", path.display());
        let src = base.join(path);
        let bytes = fs::read(&src).with_context(|| {
            format!(
                "missing {}. Prepare local assets with scripts/prepare_ssc.py",
                path.display()
            )
        })?;
        ensure!(
            format!("{:x}", Sha256::digest(&bytes)) == self.sha256,
            "hash mismatch for {}",
            path.display()
        );
        Ok(bytes)
    }

    pub(super) fn data(&self, cache: &Path, name: &str) -> Result<Vec<u8>> {
        let path = Path::new(name);
        ensure!(clean(path), "invalid data path {name}");
        let src = cache.join(path);
        if src.exists() {
            ensure!(
                src.canonicalize()? == cache.canonicalize()?.join(path),
                "unsafe data path {name}"
            );
        }
        self.read(cache, path)
    }
}

pub(super) struct Tree {
    files: BTreeMap<PathBuf, Vec<u8>>,
    target: BTreeSet<PathBuf>,
    refused: BTreeSet<PathBuf>,
    entries: Vec<PathBuf>,
    helpers: Vec<PathBuf>,
}

fn clean(path: &Path) -> bool {
    path.file_name().is_some() && path.components().all(|c| matches!(c, Component::Normal(_)))
}

// Include directories and files that -findfile- never resolves, such as a
// newly installed package. The baseline includes any CLI transformations.
pub(super) fn ado_tree(dir: &Path) -> Result<BTreeMap<PathBuf, Option<[u8; 32]>>> {
    let mut tree = BTreeMap::new();
    for entry in WalkDir::new(dir.join("ado")).follow_root_links(false) {
        let entry = entry?;
        let path = entry.path();
        let hash = if entry.file_type().is_dir() {
            None
        } else {
            ensure!(
                entry.file_type().is_file(),
                "invalid entry {}",
                path.display()
            );
            Some(Sha256::digest(fs::read(path)?).into())
        };
        tree.insert(entry.into_path(), hash);
    }
    Ok(tree)
}

pub(super) fn cli(dir: &Path) -> Command {
    let mut command = super::common::stuff_command();
    // Each package worker already occupies one slot in the shared Rayon pool.
    command.current_dir(dir).env("RAYON_NUM_THREADS", "1");
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("STUFF_") {
            command.env_remove(name);
        }
    }
    command
}

fn transform(dir: &Path, cmd: &str, paths: &[&Path]) -> Result<()> {
    let mut cli = cli(dir);
    cli.args([cmd, "--isolated", "--no-cache"]);
    if cmd == "check" {
        cli.arg("--fix-only");
    }
    let output = cli.args(paths).output()?;
    ensure!(
        output.status.success(),
        "stuff {cmd} failed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

impl Manifest {
    pub(super) fn load() -> Result<Self> {
        let path = root().join("tests/fixtures/ssc/manifest.toml");
        Ok(toml::from_str(&fs::read_to_string(path)?)?)
    }

    pub(super) fn primary(&self) -> BTreeSet<&str> {
        self.package
            .iter()
            .filter(|p| p.role == "primary")
            .map(|p| p.name.as_str())
            .collect()
    }

    pub(super) fn input<'a>(&'a self, name: &'a str) -> Result<Input<'a>> {
        if let Some(dataset) = name.strip_prefix("sysuse:") {
            ensure!(identifier(dataset), "invalid sysuse dataset {name}");
            return Ok(Input::Sysuse(dataset));
        }
        if let Some((package, install)) = name.split_once('/') {
            ensure!(
                clean(Path::new(name))
                    && !install.contains('/')
                    && Path::new(install).extension() == Some("dta".as_ref())
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b)),
                "invalid data path {name}"
            );
            let file = self
                .package
                .iter()
                .find(|p| p.name == package)
                .and_then(|p| {
                    p.file
                        .iter()
                        .find(|f| f.role == "data" && f.local && f.install == Path::new(install))
                })
                .with_context(|| format!("unknown SSC data {name}"))?;
            ensure!(
                file.provenance.as_ref().is_some_and(|s| !s.is_empty())
                    && file.usage.as_ref().is_some_and(|s| !s.is_empty()),
                "missing provenance or usage for {name}"
            );
            return Ok(Input::Cached(file));
        }
        ensure!(identifier(name), "invalid input {name}");
        let path = fixtures().join("data").join(format!("{name}.do"));
        ensure!(path.is_file(), "unknown generator {name}");
        Ok(Input::Generator(path))
    }

    pub(super) fn validate(&self, case: &Case) -> Result<()> {
        let target = self
            .package
            .iter()
            .find(|p| p.name == case.package)
            .context("unknown package")?;
        ensure!(
            case.version == target.version && !case.version.is_empty(),
            "version must match {} at {}",
            target.name,
            target.version
        );
        if let Some(mata) = &case.mata {
            ensure!(
                identifier(&mata.function)
                    && Path::new(&mata.library).extension() == Some("mlib".as_ref())
                    && target
                        .file
                        .iter()
                        .any(|f| { f.role == "runtime" && f.install == Path::new(&mata.library) }),
                "invalid Mata entry in {}",
                target.name
            );
        }
        for cmd in &case.commands {
            let file = format!("{cmd}.ado");
            ensure!(
                target
                    .file
                    .iter()
                    .any(|f| f.role == "source" && f.install.ends_with(&file)),
                "{cmd} missing from {}",
                target.name
            );
        }
        Ok(())
    }
}

impl Tree {
    pub(super) fn load(case: &Case, manifest: &Manifest, assets: &Path) -> Result<Self> {
        let ssc = root().join("tests/fixtures/ssc");
        let mut files = BTreeMap::new();
        let mut target = BTreeSet::new();
        let mut packages = BTreeSet::new();
        let mut pending = case.also.clone();
        pending.push(case.package.clone());
        while let Some(name) = pending.pop() {
            if !packages.insert(name.clone()) {
                continue;
            }
            let package = manifest
                .package
                .iter()
                .find(|p| p.name == name)
                .with_context(|| format!("unknown package {name}"))?;
            pending.extend(package.dependencies.iter().cloned());
            for file in &package.file {
                if matches!(file.role.as_str(), "archive" | "data" | "notice") {
                    continue;
                }
                let path = Path::new(&name).join(&file.install);
                ensure!(
                    clean(&file.install),
                    "invalid install path {}",
                    path.display()
                );
                let src = if file.local { assets } else { &ssc };
                let bytes = file.read(src, &path)?;
                if name == case.package && matches!(file.role.as_str(), "source" | "example") {
                    target.insert(path.clone());
                }
                ensure!(
                    files.insert(path.clone(), bytes).is_none(),
                    "duplicate {}",
                    path.display()
                );
            }
        }
        let refused: BTreeSet<_> = case
            .refused
            .iter()
            .map(|p| Path::new(&case.package).join(p))
            .collect();
        ensure!(refused.is_subset(&target), "unknown refused target");
        let locate = |name: &str, entry: bool| {
            let path = files
                .keys()
                .find(|p| p.ends_with(name) && (!entry || target.contains(*p)));
            path.cloned()
                .with_context(|| format!("unavailable file {name}"))
        };
        let entries = case
            .commands
            .iter()
            .map(|c| locate(&format!("{c}.ado"), true))
            .collect::<Result<_>>()?;
        let mut helpers = case
            .helpers
            .iter()
            .map(|h| locate(h, false))
            .collect::<Result<Vec<_>>>()?;
        if let Some(mata) = &case.mata {
            helpers.push(Path::new(&case.package).join(&mata.library));
        }
        Ok(Self {
            files,
            target,
            refused,
            entries,
            helpers,
        })
    }

    pub(super) fn blocked(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| self.refused.contains(entry))
    }

    fn verify_refusals(&self, dir: &Path) -> Result<()> {
        for path in &self.refused {
            let result = cli(dir)
                .args([
                    "format",
                    "--isolated",
                    "-n",
                    "--check",
                    "--output-format",
                    "json",
                ])
                .arg(path)
                .output()?;
            let reports: Vec<serde_json::Value> = serde_json::from_slice(&result.stdout)?;
            ensure!(
                result.status.code() == Some(2)
                    && reports.len() == 1
                    && reports[0]["code"] == "invalid-syntax",
                "unexpected refusal status {}",
                path.display()
            );
            ensure!(
                fs::read(dir.join(path))? == self.files[path],
                "modified refused file"
            );
        }
        Ok(())
    }

    pub(super) fn stage(&self, dir: &Path, variant: Variant) -> Result<Resolution> {
        let ado = dir.join("ado");
        let mut dirs = BTreeSet::new();
        for (path, data) in &self.files {
            // A refused helper must be absent in transformed trees, so any
            // attempt to load it cannot silently fall back to the original.
            if variant.package() && self.refused.contains(path) {
                continue;
            }
            let parent = ado.join(path.parent().unwrap());
            fs::create_dir_all(&parent)?;
            dirs.insert(parent);
            fs::write(ado.join(path), data)?;
        }
        if variant == Variant::Original {
            self.verify_refusals(&ado)?;
        }
        if variant == Variant::Caller {
            transform(dir, "format", &[Path::new("driver.do")])?;
        } else if variant.package() {
            let files: Vec<_> = self
                .target
                .difference(&self.refused)
                .map(PathBuf::as_path)
                .collect();
            ensure!(!files.is_empty(), "no target files");
            if matches!(variant, Variant::Fixed | Variant::Combined) {
                transform(&ado, "check", &files)?;
            }
            if matches!(variant, Variant::Formatted | Variant::Combined) {
                transform(&ado, "format", &files)?;
            }
        }
        let mut script = String::new();
        for folder in dirs {
            writeln!(script, "adopath ++ \"{}\"", folder.display())?;
        }
        writeln!(script, "mata: mata mlib index")?;
        writeln!(script, "file open resolved using paths.txt, write text")?;
        let mut expected = Vec::new();
        let mut changed = Vec::new();
        let mut digests = String::new();
        for path in self.entries.iter().chain(&self.helpers) {
            let file = path.file_name().unwrap().to_str().unwrap();
            let entry = self.entries.contains(path);
            if entry {
                let cmd = path.file_stem().unwrap().to_str().unwrap();
                writeln!(
                    script,
                    "which {cmd}\ncapture program list {cmd}\nassert _rc == 111"
                )?;
            }
            let full = ado.join(path);
            writeln!(script, "quietly findfile {file}")?;
            writeln!(script, "file write resolved \"`r(fn)'\" _n")?;
            writeln!(script, "assert \"`r(fn)'\" == \"{}\"", full.display())?;
            let bytes = fs::read(&full)?;
            if self.files[path] != bytes {
                ensure!(
                    variant.package() && self.target.contains(path),
                    "unexpected change {}",
                    path.display()
                );
                if entry {
                    changed.push(file.to_owned());
                }
            }
            let digest = Sha256::digest(bytes);
            writeln!(digests, "{digest:x}  {}", path.display())?;
            expected.push((full, digest.into()));
        }
        writeln!(script, "file close resolved")?;
        fs::write(dir.join("resolve.do"), script)?;
        fs::write(dir.join("resolved.sha256"), digests)?;
        Ok(Resolution { expected, changed })
    }
}

#[test]
fn invalid_inputs() -> Result<()> {
    let manifest = Manifest::load()?;
    for name in [
        "unknown",
        "sysuse:../auto",
        "csdid/unknown.dta",
        "csdid/csdid.ado",
        "../mpdta.dta",
        "csdid/../mpdta.dta",
        "/csdid/mpdta.dta",
        "csdid\\mpdta.dta",
    ] {
        assert!(manifest.input(name).is_err(), "{name}");
    }
    let Input::Cached(file) = manifest.input("csdid/mpdta.dta")? else {
        unreachable!()
    };
    let err = file.data(&fixtures(), "csdid/mpdta.dta").unwrap_err();
    assert!(err.to_string().contains("missing"));
    Ok(())
}

#[test]
fn missing_runtime_asset() -> Result<()> {
    let manifest = Manifest::load()?;
    let cases = super::cases::load(&manifest)?;
    // The driver fixtures contain no local SSC assets, even on licensed hosts.
    let Err(error) = Tree::load(&cases["asdoc"], &manifest, &super::fixtures()) else {
        anyhow::bail!("staged asdoc without its required library");
    };
    assert!(error.to_string().contains("lasdoc.mlib"));
    assert_eq!(
        error.downcast_ref::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
    Ok(())
}

pub(super) struct Resolution {
    expected: Vec<(PathBuf, [u8; 32])>,
    pub changed: Vec<String>,
}

impl Resolution {
    pub(super) fn verify(&self, found: &str) -> Result<()> {
        ensure!(
            found.lines().count() == self.expected.len(),
            "missing loaded path"
        );
        for (actual, (path, hash)) in found.lines().zip(&self.expected) {
            ensure!(
                Path::new(actual) == path,
                "wrong ado tree: expected {}, got {actual}",
                path.display()
            );
            ensure!(
                Sha256::digest(fs::read(actual)?).as_slice() == hash,
                "staged file changed: {}",
                path.display()
            );
        }
        Ok(())
    }
}
