//! Licensed differential tests. One Stata executable per invocation and one
//! process and working directory per variant. No downloads or user ado paths.
use anyhow::{Context, Result, bail, ensure};
use observe::Observations;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use stage::{Input, Manifest, Tree};
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

mod cases;
#[path = "../common/mod.rs"]
mod common;
mod installed;
mod observe;
mod stage;

#[derive(Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    package: String,
    version: String,
    input: Option<String>,
    #[serde(default)]
    inputs: BTreeMap<String, String>,
    #[serde(default)]
    readonly_ado: bool,
    #[serde(default)]
    commands: Vec<String>,
    mata: Option<Mata>,
    absolute: f64,
    relative: f64,
    #[serde(default)]
    helpers: Vec<String>,
    #[serde(default)]
    also: Vec<String>,
    #[serde(default)]
    refused: Vec<String>,
    #[serde(default)]
    scalars: Vec<String>,
    #[serde(default)]
    matrices: Vec<String>,
    #[serde(default)]
    variables: Vec<String>,
    #[serde(default)]
    approximate: Vec<String>,
    #[serde(default)]
    exports: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Mata {
    function: String,
    library: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Variant {
    Original,
    Formatted,
    Fixed,
    Combined,
    Caller,
}

impl Variant {
    fn package(self) -> bool {
        matches!(self, Self::Formatted | Self::Fixed | Self::Combined)
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixtures() -> PathBuf {
    root().join("tests/fixtures/stata")
}

struct Runner {
    executable: PathBuf,
    work: PathBuf,
    build: Option<String>,
    inputs: BTreeMap<String, Vec<u8>>,
}

impl Runner {
    fn new() -> Result<Self> {
        let executable =
            env::var_os("STUFF_STATA").context("set STUFF_STATA to a licensed batch executable")?;
        Self::with_executable(Path::new(&executable))
    }

    fn with_executable(executable: &Path) -> Result<Self> {
        let executable = fs::canonicalize(executable)?;
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let work = env::temp_dir().join(format!("stuff-stata-{}-{stamp}", std::process::id()));
        // The batch logs can include registration details from Stata's banner.
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            fs::DirBuilder::new().mode(0o700).create(&work)?;
        }
        #[cfg(not(unix))]
        fs::create_dir(&work)?;
        let work = work.canonicalize()?;
        eprintln!("Stata logs: {}", work.display());
        Ok(Self {
            executable,
            work,
            build: None,
            inputs: BTreeMap::new(),
        })
    }

    fn batch(&mut self, dir: &Path, script: &str) -> Result<()> {
        let scratch = dir.join("scratch");
        fs::create_dir(&scratch)?;
        fs::copy(fixtures().join("setup.do"), dir.join("setup.do"))?;
        fs::write(dir.join("profile.do"), "* Private batch profile\n")?;
        fs::write(dir.join("run.do"), format!("include setup.do\n{script}\n"))?;
        let mut child = Command::new(&self.executable)
            .current_dir(dir)
            .env("HOME", dir)
            .env("STATATMP", &scratch)
            .env("TMPDIR", &scratch)
            .env_remove("S_ADO")
            .args(["-b", "do", "run.do"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()?;
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait()? {
                ensure!(status.success(), "batch exited with {status}");
                break;
            }
            if start.elapsed() > Duration::from_secs(90) {
                child.kill()?;
                child.wait()?;
                bail!("batch timeout");
            }
            thread::sleep(Duration::from_millis(25));
        }
        let build = fs::read_to_string(dir.join("build.txt"))
            .context("Stata did not initialize, check executable and license")?;
        ensure!(!build.trim().is_empty(), "missing Stata build");
        ensure!(
            self.build.get_or_insert_with(|| build.clone()) == &build,
            "Stata build changed"
        );
        Ok(())
    }

    fn prepare_inputs(
        &mut self,
        cases: &BTreeMap<String, Case>,
        manifest: &Manifest,
    ) -> Result<()> {
        let cache = root().join("target/ssc");
        let mut setup = BTreeMap::new();
        for (_, name) in cases.values().flat_map(Case::inputs) {
            setup.insert(name, manifest.input(name)?);
        }
        let missing: Vec<_> = setup
            .iter()
            .filter(|(name, input)| {
                matches!(input, Input::Cached(_)) && !cache.join(name).is_file()
            })
            .map(|(&name, _)| name)
            .collect();
        if !missing.is_empty() {
            let status = Command::new("python3")
                .arg(root().join("scripts/prepare_ssc.py"))
                .arg("--data")
                .args(&missing)
                .status()
                .context("could not prepare SSC data")?;
            ensure!(status.success(), "failed to prepare SSC data {missing:?}");
        }
        for (&name, input) in &setup {
            if let Input::Cached(file) = input {
                self.inputs
                    .insert(name.to_owned(), file.data(&cache, name)?);
            }
        }
        for (name, input) in setup {
            let dir = self.work.join(format!("data-{}", name.replace(':', "-")));
            let script = match input {
                Input::Cached(_) => continue,
                Input::Generator(path) => {
                    fs::create_dir(&dir)?;
                    fs::copy(path, dir.join("generate.do"))?;
                    "do generate.do".to_owned()
                }
                Input::Sysuse(dataset) => {
                    fs::create_dir(&dir)?;
                    format!("sysuse {dataset}, clear")
                }
            };
            self.batch(&dir, &format!("{script}\nsave input.dta"))?;
            let data = fs::read(dir.join("input.dta"))
                .with_context(|| format!("failed to prepare {name}, see {}", dir.display()))?;
            ensure!(!data.is_empty(), "empty input {name}");
            self.inputs.insert(name.to_owned(), data);
        }
        Ok(())
    }

    fn stage_inputs(&self, case: &Case, dir: &Path) -> Result<()> {
        let mut hashes = String::new();
        for (alias, name) in case.inputs() {
            let bytes = self
                .inputs
                .get(name)
                .with_context(|| format!("missing input {name}"))?;
            fs::write(dir.join(format!("{alias}.dta")), bytes)?;
            writeln!(hashes, "{:x}  {alias}.dta  {name}", Sha256::digest(bytes))?;
        }
        fs::write(dir.join("inputs.sha256"), hashes)?;
        Ok(())
    }

    fn run_driver(&mut self, dir: &Path, case: &Case, marker: &str) -> Result<()> {
        let mut script = String::new();
        if case.input.is_some() {
            script.push_str("use input.dta\n");
        }
        script.push_str("do resolve.do\ndo driver.do\n");
        if let Some(mata) = &case.mata {
            writeln!(
                script,
                "log using mata.log, text name(mata_entry)\nmata: mata which {}()\nlog close mata_entry",
                mata.function
            )?;
        }
        for command in &case.commands {
            writeln!(script, "quietly program list {command}")?;
        }
        writeln!(
            script,
            "do observe.do\nmata: stuff_collect(\"{}\", \"{}\", \"{}\")",
            case.scalars.join(" "),
            case.matrices.join(" "),
            case.variables.join(" ")
        )?;
        writeln!(
            script,
            "file open done using batch.done, write text\nfile write done \"{marker}\"\nfile close done"
        )?;
        let before = case
            .readonly_ado
            .then(|| stage::ado_tree(dir))
            .transpose()?;
        self.batch(dir, &script)?;
        if let Some(before) = before {
            ensure!(stage::ado_tree(dir)? == before, "private ado tree changed");
        }
        complete(dir, marker)
    }

    fn run(
        &mut self,
        id: &str,
        case: &Case,
        tree: &Tree,
        variant: Variant,
        driver: &str,
    ) -> Result<Observations> {
        let dir = self.work.join(format!("{id}-{variant:?}"));
        fs::create_dir(&dir)?;
        self.stage_inputs(case, &dir)?;
        fs::copy(fixtures().join("observe.do"), dir.join("observe.do"))?;
        let staged = case.indent_calls(driver)?;
        let path = dir.join("driver.do");
        fs::write(&path, &staged)?;
        let resolution = tree.stage(&dir, variant)?;
        let mut source = fs::read_to_string(&path)?;
        if variant == Variant::Caller {
            ensure!(
                source != staged && source == driver,
                "formatting must restore exactly the reviewed package calls"
            );
        } else {
            ensure!(source == staged, "unexpected caller change in {variant:?}");
        }
        let marker = format!("{id}-{variant:?}");
        // Put this inside the driver. Stata may exit a do-file early with rc=0.
        writeln!(
            source,
            "\nfile open done using driver.done, write text\nfile write done \"{marker}\"\nfile close done"
        )?;
        fs::write(path, source)?;
        self.run_driver(&dir, case, &marker)?;
        let paths = fs::read_to_string(dir.join("paths.txt"))?;
        resolution.verify(&paths)?;
        if let Some(mata) = &case.mata {
            let library = mata.library.strip_suffix(".mlib").unwrap();
            let function = format!("{}():", mata.function);
            let log = fs::read_to_string(dir.join("mata.log"))?;
            ensure!(
                log.lines()
                    .any(|line| line.split_whitespace().eq([function.as_str(), library])),
                "missing Mata resolution {function} {library}"
            );
        }
        let observed = Observations::read(&dir, case)?;
        if id == "estout" && variant == Variant::Original {
            observed.control(case)?;
            // Use an existing file with the same digest. The path alone must
            // distinguish a staged command from the pristine fixture.
            let first = paths.lines().next().context("missing pilot entry")?;
            let entry = Path::new(first).file_name().context("missing ado name")?;
            let pristine = root().join("tests/fixtures/ssc/estout").join(entry);
            ensure!(
                fs::read(first)? == fs::read(&pristine)?,
                "different pilot bytes"
            );
            let wrong = paths.replacen(first, &pristine.canonicalize()?.to_string_lossy(), 1);
            ensure!(
                resolution.verify(&wrong).is_err(),
                "accepted the wrong ado tree"
            );
            let early = self.work.join("early-exit");
            fs::create_dir(&early)?;
            fs::write(early.join("driver.do"), "exit 0\n")?;
            self.batch(&early, "do driver.do\nfile open done using batch.done, write text\nfile write done \"early\"\nfile close done")?;
            ensure!(
                early.join("batch.done").exists() && complete(&early, "early").is_err(),
                "early exit control failed"
            );
            eprintln!("estout negative controls passed");
        }
        if variant.package() {
            eprintln!(
                "{id} {variant:?} changed loaded commands: {:?}",
                resolution.changed
            );
            ensure!(
                !resolution.changed.is_empty(),
                "no loaded command changed in {variant:?}"
            );
        }
        Ok(observed)
    }

    fn case(&mut self, id: &str, case: &Case, manifest: &Manifest) -> Result<bool> {
        let driver = fs::read_to_string(fixtures().join("cases").join(format!("{id}.do")))?;
        let tree = Tree::load(case, manifest, &root().join("target/ssc"))?;
        let original = self
            .run(id, case, &tree, Variant::Original, &driver)
            .context("Original")?;
        let mut completed = vec![Variant::Original];
        for variant in [
            Variant::Formatted,
            Variant::Fixed,
            Variant::Combined,
            Variant::Caller,
        ] {
            if variant.package() && (tree.blocked() || case.mata.is_some()) {
                continue;
            }
            self.run(id, case, &tree, variant, &driver)
                .and_then(|current| original.compare(&current, case))
                .with_context(|| format!("{variant:?}"))?;
            completed.push(variant);
        }
        let status = if tree.blocked() {
            "BLOCKED package variants, caller matched"
        } else if case.mata.is_some() {
            "compiled Mata library, caller matched"
        } else if case.refused.is_empty() {
            "3 package variants and caller matched"
        } else {
            "3 package variants and caller matched, excluded refused helper"
        };
        eprintln!("{id} {}: {status}", case.version);
        // Keep logs, observed results, resolved paths and their digests.
        // Delete only the duplicate package trees for completed cases.
        for variant in completed {
            fs::remove_dir_all(self.work.join(format!("{id}-{variant:?}/ado")))?;
        }
        Ok(tree.blocked())
    }
}

fn complete(dir: &Path, marker: &str) -> Result<()> {
    for name in ["driver.done", "batch.done"] {
        let actual =
            fs::read_to_string(dir.join(name)).with_context(|| format!("missing {name}"))?;
        ensure!(actual == marker, "wrong marker in {name}");
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn isolated_inputs() -> Result<()> {
    let mut runner = Runner::with_executable(Path::new("/usr/bin/true"))?;
    let manifest = Manifest::load()?;
    let cases = cases::load(&manifest)?;
    let name = "csdid/mpdta.dta";
    let Input::Cached(file) = manifest.input(name)? else {
        unreachable!()
    };
    let cache = runner.work.join("cache");
    fs::create_dir_all(cache.join("csdid"))?;
    fs::write(cache.join(name), b"corrupt")?;
    let err = file.data(&cache, name).unwrap_err();
    assert!(err.to_string().contains("hash mismatch"));
    runner
        .inputs
        .insert(name.to_owned(), fs::read(cache.join(name))?);
    runner
        .inputs
        .insert("sysuse:auto".to_owned(), b"auto".to_vec());
    runner.inputs.insert("panel".to_owned(), b"panel".to_vec());
    for id in ["csdid_mpdta", "csdid_cov", "moremata"] {
        let case = &cases[id];
        for variant in [Variant::Original, Variant::Caller] {
            let dir = runner.work.join(format!("{id}-{variant:?}"));
            fs::create_dir(&dir)?;
            runner.stage_inputs(case, &dir)?;
            for (alias, source) in case.inputs() {
                let path = dir.join(format!("{alias}.dta"));
                assert_eq!(fs::read(&path)?, runner.inputs[source]);
                fs::write(path, b"changed")?;
            }
        }
    }
    assert_eq!(fs::read(cache.join(name))?, b"corrupt");
    fs::remove_dir_all(runner.work)?;
    Ok(())
}

#[cfg(unix)]
#[test]
fn successful_exit_without_startup_evidence() -> Result<()> {
    let mut runner = Runner::with_executable(Path::new("/usr/bin/true"))?;
    let dir = runner.work.clone();
    let result = runner.batch(&dir, "exit 0");
    fs::remove_dir_all(dir)?;
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("did not initialize")
    );
    assert!(runner.build.is_none());
    Ok(())
}

#[test]
#[ignore = "requires a licensed Stata installation with vendor source files"]
fn installed_sources() -> Result<()> {
    installed::run(&mut Runner::new()?)
}

#[test]
#[ignore = "requires licensed Stata and staged runtime assets"]
fn packages() -> Result<()> {
    let mut runner = Runner::new()?;
    let manifest = Manifest::load()?;
    let mut cases = cases::load(&manifest)?;
    let total = cases.len();
    cases::select(&mut cases, env::var_os("STUFF_STATA_CASE").as_deref())?;
    runner.prepare_inputs(&cases, &manifest)?;
    let mut blocked = Vec::new();
    let mut compiled = Vec::new();
    let mut refused = BTreeSet::new();
    let mut exercised = BTreeSet::new();
    for (id, case) in &cases {
        let skipped = runner.case(id, case, &manifest).with_context(|| {
            format!(
                "{id} {} on Stata {}. Logs in {}. Reproduce with STUFF_STATA={} STUFF_STATA_CASE={id} cargo test -p stuff --test stata --locked --offline -- --ignored --exact packages --nocapture",
                case.version,
                runner.build.as_deref().unwrap_or("unknown").trim(),
                runner.work.display(),
                runner.executable.display(),
            )
        })?;
        if skipped {
            blocked.push(id.as_str());
        } else if case.mata.is_some() {
            compiled.push(id.as_str());
        } else if manifest.primary().contains(case.package.as_str()) {
            exercised.insert(&case.package);
        }
        for file in &case.refused {
            refused.insert(format!("{}/{file}", case.package));
        }
    }
    let count = cases.len();
    let transformed = count - blocked.len() - compiled.len();
    let matched = 3 * transformed;
    let mut summary = format!(
        "Stata {}: {count}/{total} cases, {}/{} primary distributions with changed commands.\n\
         {count} originals, {matched} matched package variants, {count} matched callers, {} comparisons in total.\n\
         {} blocked package variants {blocked:?}. Compiled Mata callers {compiled:?}. Refused files {refused:?}.",
        runner.build.context("zero executed cases")?.trim(),
        exercised.len(),
        manifest.primary().len(),
        matched + count,
        3 * blocked.len()
    );
    for id in cases.keys() {
        let hashes = fs::read_to_string(runner.work.join(format!("{id}-Original/inputs.sha256")))?;
        writeln!(summary, "\n{id}\n{hashes}")?;
    }
    eprintln!("{summary}");
    fs::write(runner.work.join("summary.txt"), summary)?;
    Ok(())
}
