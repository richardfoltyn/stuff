//! Licensed differential tests. One Stata executable per invocation and one
//! process and working directory per variant. No downloads or user ado paths.
use anyhow::{Context, Result, bail, ensure};
use observe::Observations;
use serde::Deserialize;
use stage::{Manifest, Tree};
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
mod installed;
mod observe;
mod stage;

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    package: String,
    version: String,
    input: String,
    commands: Vec<String>,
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
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&work)?;
        let work = work.canonicalize()?;
        eprintln!("Stata logs: {}", work.display());
        Ok(Self {
            executable,
            work,
            build: None,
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

    fn input(&mut self, name: &str) -> Result<PathBuf> {
        let dir = self.work.join(format!("data-{name}"));
        let data = dir.join("input.dta");
        if !data.exists() {
            fs::create_dir(&dir)?;
            fs::copy(
                fixtures().join("data").join(format!("{name}.do")),
                dir.join("generate.do"),
            )?;
            self.batch(&dir, "do generate.do\nsave input.dta")?;
            ensure!(
                data.metadata().is_ok_and(|m| m.len() > 0),
                "failed to generate {name}, see {}",
                dir.display()
            );
        }
        Ok(data)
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
        fs::copy(self.input(&case.input)?, dir.join("input.dta"))?;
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
        let mut script = String::from("use input.dta\ndo resolve.do\ndo driver.do\n");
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
        self.batch(&dir, &script)?;
        complete(&dir, &marker)?;
        let paths = fs::read_to_string(dir.join("paths.txt"))?;
        resolution.verify(&paths)?;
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
            if tree.blocked() && variant.package() {
                continue;
            }
            self.run(id, case, &tree, variant, &driver)
                .and_then(|current| original.compare(&current, case))
                .with_context(|| format!("{variant:?}"))?;
            completed.push(variant);
        }
        let status = if tree.blocked() {
            "BLOCKED package variants, caller matched"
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
    let mut blocked = Vec::new();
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
        } else {
            exercised.insert(&case.package);
        }
        for file in &case.refused {
            refused.insert(format!("{}/{file}", case.package));
        }
    }
    let count = cases.len();
    let transformed = count - blocked.len();
    let matched = 3 * transformed;
    let summary = format!(
        "Stata {}: {count}/{total} cases, {}/{} primary distributions with changed commands.\n\
         {count} originals, {matched} matched package variants, {count} matched callers, {} comparisons in total.\n\
         {} blocked package variants {blocked:?}. Refused files {refused:?}.",
        runner.build.context("zero executed cases")?.trim(),
        exercised.len(),
        manifest.primary().len(),
        matched + count,
        3 * blocked.len()
    );
    eprintln!("{summary}");
    fs::write(runner.work.join("summary.txt"), summary)?;
    Ok(())
}
