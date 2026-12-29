//! Check fixture inventory without a license or optional runtime assets.
//! The licensed runner uses the same checks before applying a case filter.
use super::{Case, fixtures, root, stage::Manifest};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    fs,
    path::Path,
};

#[derive(Deserialize)]
struct Outcome {
    format: String,
}

pub(super) fn identifier(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && !name.as_bytes()[0].is_ascii_digit()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn filename(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn unique(names: &[String], valid: fn(&str) -> bool) -> bool {
    names.iter().all(|name| valid(name))
        && names.iter().collect::<BTreeSet<_>>().len() == names.len()
}

impl Case {
    pub(super) fn inputs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.input
            .as_deref()
            .map(|name| ("input", name))
            .into_iter()
            .chain(
                self.inputs
                    .iter()
                    .map(|(name, source)| (name.as_str(), source.as_str())),
            )
    }

    // The reviewed drivers put direct calls at the start of a physical line.
    // Vary only their indentation, leaving setup and result extraction alone.
    pub(super) fn indent_calls(&self, driver: &str) -> Result<String> {
        let mut staged = String::new();
        for line in driver.split_inclusive('\n') {
            let first = line.trim_start().split([' ', ',']).next().unwrap();
            if self.commands.iter().any(|command| command == first)
                || self.mata.as_ref().is_some_and(|mata| {
                    first == "mata:" && line.contains(&format!("{}(", mata.function))
                })
            {
                staged.push_str("    ");
            }
            staged.push_str(line);
        }
        ensure!(staged != driver, "no direct call to a declared entry point");
        Ok(staged)
    }

    fn validate(&self, manifest: &Manifest, outcomes: &BTreeMap<String, Outcome>) -> Result<()> {
        manifest.validate(self)?;
        ensure!(
            self.commands.is_empty() == self.mata.is_some(),
            "declare commands or a Mata function"
        );
        ensure!(
            !self.inputs.contains_key("input") && self.inputs.keys().all(|name| identifier(name)),
            "invalid input name"
        );
        ensure!(
            [self.absolute, self.relative]
                .iter()
                .all(|n| n.is_finite() && *n >= 0.0),
            "invalid tolerance"
        );
        for names in [
            &self.commands,
            &self.scalars,
            &self.matrices,
            &self.variables,
            &self.approximate,
        ] {
            ensure!(
                unique(names, identifier),
                "invalid or duplicate name in {names:?}"
            );
        }
        ensure!(
            unique(&self.helpers, filename) && unique(&self.also, filename),
            "invalid or duplicate dependency"
        );
        ensure!(
            self.approximate.iter().all(|s| self.variables.contains(s)),
            "unknown approximate column"
        );
        ensure!(
            !(self.scalars.is_empty()
                && self.matrices.is_empty()
                && self.variables.is_empty()
                && self.exports.is_empty()),
            "no required outputs"
        );
        for (file, required) in &self.exports {
            ensure!(
                filename(file) && !required.is_empty() && required.iter().all(|s| !s.is_empty()),
                "invalid export {file}"
            );
        }

        let prefix = format!("{}/", self.package);
        let refused: BTreeSet<_> = outcomes
            .iter()
            .filter(|(_, row)| row.format == "refused")
            .filter_map(|(name, _)| name.strip_prefix(&prefix))
            .collect();
        ensure!(
            self.refused.len() == refused.len()
                && self
                    .refused
                    .iter()
                    .map(String::as_str)
                    .collect::<BTreeSet<_>>()
                    == refused,
            "expected refusals {refused:?}"
        );
        Ok(())
    }
}

fn files(dir: &Path) -> Result<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| anyhow::anyhow!("invalid fixture name"))?;
        ensure!(
            entry.file_type()?.is_file() && entry.metadata()?.len() > 0,
            "invalid or empty {name}"
        );
        names.insert(name);
    }
    Ok(names)
}

pub(super) fn load(manifest: &Manifest) -> Result<BTreeMap<String, Case>> {
    let snapshot = root().join("tests/fixtures/ssc/expectations.toml");
    let outcomes: BTreeMap<String, Outcome> = toml::from_str(&fs::read_to_string(snapshot)?)?;
    let dir = fixtures().join("cases");
    let mut pending = files(&dir)?;
    let mut inputs = BTreeSet::new();
    let mut cases = BTreeMap::new();
    for file in pending.clone() {
        let Some(id) = file.strip_suffix(".toml") else {
            continue;
        };
        ensure!(
            identifier(id) && pending.remove(&format!("{id}.do")),
            "invalid case or missing driver {id}"
        );
        pending.remove(&file);
        let case: Case =
            toml::from_str(&fs::read_to_string(dir.join(&file))?).with_context(|| file.clone())?;
        case.validate(manifest, &outcomes)
            .with_context(|| file.clone())?;
        for (_, name) in case.inputs() {
            if let super::stage::Input::Generator(path) = manifest.input(name)? {
                inputs.insert(path.file_name().unwrap().to_string_lossy().into_owned());
            }
        }
        cases.insert(id.to_owned(), case);
    }
    ensure!(
        !cases.is_empty() && pending.is_empty(),
        "missing cases or orphan fixtures {pending:?}"
    );
    ensure!(
        inputs == files(&fixtures().join("data"))?,
        "input fixture mismatch, expected {inputs:?}"
    );
    let covered = cases
        .values()
        .map(|c| c.package.as_str())
        .collect::<BTreeSet<_>>();
    let primary = manifest.primary();
    ensure!(
        primary.is_subset(&covered),
        "missing primary distributions: {:?}",
        primary.difference(&covered).collect::<Vec<_>>()
    );
    Ok(cases)
}

pub(super) fn select(cases: &mut BTreeMap<String, Case>, filter: Option<&OsStr>) -> Result<()> {
    if let Some(filter) = filter {
        let filter = filter.to_str().context("invalid STUFF_STATA_CASE")?;
        let selected: BTreeSet<_> = filter.split(',').collect();
        for id in &selected {
            ensure!(cases.contains_key(*id), "unknown or empty case {id:?}");
        }
        cases.retain(|id, _| selected.contains(id.as_str()));
    }
    ensure!(!cases.is_empty(), "zero cases selected");
    Ok(())
}

#[test]
fn case_selection() -> Result<()> {
    let mut cases = BTreeMap::new();
    assert!(select(&mut cases, None).is_err());
    cases.insert("estout".to_owned(), Case::default());
    cases.insert("asdoc".to_owned(), Case::default());
    for filter in ["", "unknown", "estout,", "asdoc,unknown"] {
        assert!(select(&mut cases, Some(OsStr::new(filter))).is_err());
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        assert!(select(&mut cases, Some(OsStr::from_bytes(b"\xff"))).is_err());
    }
    select(&mut cases, None)?;
    assert_eq!(cases.len(), 2);
    select(&mut cases, Some(OsStr::new("estout")))?;
    assert_eq!(cases.keys().collect::<Vec<_>>(), ["estout"]);
    Ok(())
}

#[test]
fn offline_inventory() -> Result<()> {
    let manifest = Manifest::load()?;
    let cases = load(&manifest)?;
    let mut selected = cases.clone();
    select(&mut selected, Some(OsStr::new("csdid_mpdta,csdid_cov")))?;
    assert_eq!(selected.len(), 2);
    for case in selected.values() {
        assert_eq!(case.commands[0], "csdid");
    }
    assert_eq!(selected["csdid_mpdta"].input, selected["csdid_cov"].input);
    for id in ["require", "require_file", "freduse_local"] {
        assert!(cases[id].inputs().next().is_none(), "{id}");
    }
    let mut duplicate = cases["csdid_mpdta"].clone();
    duplicate.commands.push("csdid".to_owned());
    assert!(duplicate.validate(&manifest, &BTreeMap::new()).is_err());
    for (id, case) in cases {
        let driver = fs::read_to_string(fixtures().join("cases").join(format!("{id}.do")))?;
        let staged = case.indent_calls(&driver)?;
        let formatted = stuff_stata_formatter::format_module_source(
            &staged,
            stuff_stata_formatter::StataFormatOptions::default(),
        )?;
        assert_eq!(formatted.as_code(), driver, "caller {id}");
    }
    Ok(())
}
