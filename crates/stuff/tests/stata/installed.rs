//! Exercise the real formatter on private copies of the installed library.
use super::{Runner, stage::cli};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufWriter, Write},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    process::Output,
};

mod baseline;
mod inventory;
mod validation;

struct Record {
    name: String,
    original: PathBuf,
    hash: Option<String>,
    outcome: &'static str,
    diagnostic: Option<String>,
    failure: Option<String>,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn invoke(dir: &Path, names: &[&str], flags: &[&str]) -> Result<Output> {
    ensure!(!names.is_empty(), "empty CLI batch");
    let output = cli(dir)
        .env("RAYON_NUM_THREADS", "4")
        .args(["format", "--isolated", "--no-cache", "--color=never"])
        .args(flags)
        .arg("--")
        .args(names)
        .output()?;
    ensure!(
        output.status.code().is_some() && output.stderr.is_empty(),
        "formatter {:?}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(output)
}

#[derive(Deserialize)]
struct Report {
    filename: PathBuf,
    code: String,
    message: String,
    fix: Option<serde::de::IgnoredAny>,
}

// Check the diagnostic from the executable, including its file identity.
// Files with no record must still be counted by the subsequent clean pass.
fn classify(dir: &Path, rows: &mut [Record]) -> Result<()> {
    let names: Vec<_> = rows.iter().map(|r| r.name.as_str()).collect();
    let output = invoke(dir, &names, &["--check", "--output-format", "json-lines"])?;
    let mut reports = BTreeMap::new();
    for line in std::str::from_utf8(&output.stdout)?.lines() {
        let report: Report = serde_json::from_str(line)?;
        ensure!(
            reports.insert(report.filename.clone(), report).is_none(),
            "duplicate CLI record"
        );
    }
    let mut status = i32::from(!reports.is_empty());
    for row in rows {
        let Some(report) = reports.remove(&dir.join(&row.name)) else {
            row.outcome = "unchanged";
            continue;
        };
        match report.code.as_str() {
            "unformatted" if report.fix.is_some() => row.outcome = "changed",
            "invalid-syntax" if report.fix.is_none() => {
                status = 2;
                row.outcome = "refused";
                if !baseline::known(
                    &row.name,
                    row.hash.as_deref().context("missing input hash")?,
                    &report.message,
                ) {
                    row.failure = Some("unreviewed refusal".into());
                }
                row.diagnostic = Some(report.message);
            }
            _ => anyhow::bail!("{}: {} {}", row.name, report.code, report.message),
        }
    }
    ensure!(
        reports.is_empty() && output.status.code() == Some(status),
        "unexpected CLI report or status"
    );
    Ok(())
}

fn refused(dir: &Path, row: &Record, source: &[u8]) -> Result<()> {
    // Check an individual failed write, so an error in a sibling cannot mask
    // an unexpected success or a worker panic.
    let output = cli(dir)
        .args(["format", "--isolated", "--no-cache", "--color=never", "--"])
        .arg(&row.name)
        .output()?;
    let message = std::str::from_utf8(&output.stderr)?;
    ensure!(
        fs::read(dir.join(&row.name))? == source,
        "wrote refused {}",
        row.name
    );
    ensure!(
        output.status.code() == Some(2)
            && output.stdout.is_empty()
            && message.lines().count() == 1
            && message.starts_with("error: Failed to parse ")
            && message
                .trim_end()
                .ends_with(row.diagnostic.as_deref().unwrap()),
        "unexpected refusal for {}: {message}",
        row.name
    );
    Ok(())
}

fn batch(dir: &Path, rows: &mut [Record]) -> Result<()> {
    let mut inputs = Vec::new();
    for row in rows.iter() {
        let bytes = fs::read(&row.original)?;
        ensure!(
            Some(digest(&bytes)) == row.hash,
            "input changed before staging"
        );
        let path = dir.join(&row.name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&path, &bytes)?;
        inputs.push(bytes);
    }
    classify(dir, rows)?;
    let mut accepted = Vec::new();
    let mut changed = false;
    for (row, source) in rows.iter().zip(inputs) {
        ensure!(
            fs::read(dir.join(&row.name))? == source,
            "--check wrote {}",
            row.name
        );
        if row.outcome == "refused" {
            refused(dir, row, &source)?;
        } else {
            changed |= row.outcome == "changed";
            accepted.push((row, source));
        }
    }
    if accepted.is_empty() {
        return Ok(());
    }

    let names: Vec<_> = accepted.iter().map(|(r, _)| r.name.as_str()).collect();
    let write = ["--exit-non-zero-on-format"];
    let result = invoke(dir, &names, &write)?;
    ensure!(
        result.status.code() == Some(i32::from(changed)),
        "unexpected first write status"
    );
    for (row, source) in &mut accepted {
        let bytes = fs::read(dir.join(&row.name))?;
        ensure!(
            (*source != bytes) == (row.outcome == "changed"),
            "wrong write status for {}",
            row.name
        );
        validation::equivalent(std::str::from_utf8(source)?, std::str::from_utf8(&bytes)?)
            .with_context(|| row.name.clone())?;
        *source = bytes;
    }

    // A skipped or excluded file could otherwise look like a stable input.
    for (flags, suffix) in [
        (write.as_slice(), "left unchanged"),
        (&["--check"][..], "already formatted"),
    ] {
        let output = invoke(dir, &names, flags)?;
        let count = names.len();
        let plural = if count == 1 { "" } else { "s" };
        ensure!(
            output.status.success()
                && output.stdout == format!("{count} file{plural} {suffix}\n").as_bytes(),
            "unclean or incomplete {flags:?} for {count} files"
        );
        for (row, bytes) in &accepted {
            ensure!(
                fs::read(dir.join(&row.name))? == *bytes,
                "unstable {} on {flags:?}",
                row.name
            );
        }
    }
    Ok(())
}

fn checked_batch(dir: &Path, rows: &mut [Record]) -> Result<()> {
    catch_unwind(AssertUnwindSafe(|| batch(dir, rows)))
        .unwrap_or_else(|_| Err(anyhow::anyhow!("sweep panicked")))
}

// Retry failed batches one file at a time in a separate tree to attribute
// failures correctly. A batch-only failure must still fail the test.
fn sweep(dir: &Path, rows: &mut [Record]) -> Vec<String> {
    let mut failures = Vec::new();
    for chunk in rows.chunks_mut(64) {
        if chunk.iter().all(|r| r.hash.is_some()) {
            match checked_batch(dir, chunk) {
                Ok(()) => continue,
                Err(error) => {
                    failures.push(format!("batch starting at {}: {error:#}", chunk[0].name));
                }
            }
        }
        for row in chunk {
            if row.hash.is_none() {
                continue;
            }
            row.diagnostic = None;
            row.outcome = "pending";
            if let Err(error) = checked_batch(&dir.join("retry"), std::slice::from_mut(row)) {
                row.failure = Some(format!("{error:#}"));
            }
        }
    }
    failures
}

pub(super) fn run(runner: &mut Runner) -> Result<()> {
    let inventory = inventory::discover(runner)?;
    let build = runner
        .build
        .as_deref()
        .context("missing Stata build")?
        .trim();
    verify(&runner.work, build, inventory)
}

fn verify(work: &Path, build: &str, inventory: inventory::Inventory) -> Result<()> {
    let dir = work.join("copies");
    fs::create_dir(&dir)?;
    // Take all fingerprints before the first CLI invocation. A failed
    // initial read has no digest and cannot be called a changed original.
    let mut rows = Vec::with_capacity(inventory.files.len());
    for (name, original) in inventory.files {
        let input = fs::read(&original);
        rows.push(Record {
            name,
            original,
            hash: input.as_deref().ok().map(digest),
            outcome: "pending",
            diagnostic: None,
            failure: input.err().map(|e| format!("input read failed: {e}")),
        });
    }
    ensure!(!rows.is_empty(), "empty installation");
    let failures = sweep(&dir, &mut rows);

    let mut totals = BTreeMap::new();
    let mut categories = BTreeMap::new();
    for row in &mut rows {
        if let Some(hash) = &row.hash
            && !fs::read(&row.original).is_ok_and(|bytes| digest(&bytes) == *hash)
        {
            row.failure = Some("original changed or unreadable".into());
        }
        if row.outcome == "pending" && row.failure.is_none() {
            row.failure = Some("missing coverage".into());
        }
        if row.failure.is_some() {
            row.outcome = "failed";
        }
        *totals.entry(row.outcome).or_insert(0usize) += 1;
        if let Some(message) = &row.diagnostic {
            *categories.entry(message.clone()).or_insert(0usize) += 1;
        }
    }
    let mut report = BufWriter::new(fs::File::create(work.join("installed.jsonl"))?);
    for row in &rows {
        writeln!(
            report,
            "{}",
            json!({
                "build": build, "path": row.name, "sha256": row.hash, "outcome": row.outcome,
                "diagnostic": row.diagnostic, "failure": row.failure
            })
        )?;
    }
    report.flush()?;
    let summary = json!({
        "build": build, "supported": rows.len(), "outcomes": totals,
        "diagnostics": categories, "unsupported": inventory.unsupported,
        "batch_failures": failures
    });
    // Formatter errors can contain private paths or source. Keep all details
    // in the runner's private reports, even when a subprocess crashes.
    eprintln!(
        "{} installed sources: {totals:?}, {} failed batches",
        rows.len(),
        failures.len()
    );
    fs::write(
        work.join("installed-summary.json"),
        serde_json::to_string_pretty(&summary)?,
    )?;
    ensure!(
        failures.is_empty() && !totals.contains_key("failed"),
        "installed source sweep failed. See installed.jsonl and installed-summary.json"
    );
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn unexpected_refusal_fails_without_losing_sibling_results() -> Result<()> {
    let work = std::env::temp_dir().join(format!("stuff-sweep-{}", std::process::id()));
    fs::create_dir(&work)?;
    // Match the working directory reported by the CLI when macOS symlinks /var.
    let work = dunce::canonicalize(work)?;
    let mut inventory = inventory::Inventory::default();
    for (name, source) in [
        ("bad.ado", "generate x =\n"),
        ("clean.do", "display 1\n"),
        ("change.do", "generate x=1\n"),
    ] {
        let path = work.join(name);
        fs::write(&path, source)?;
        inventory.files.insert(format!("base/{name}"), path);
    }
    assert!(verify(&work, "synthetic", inventory).is_err());
    let rows = fs::read_to_string(work.join("installed.jsonl"))?;
    let rows: Vec<serde_json::Value> = rows
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?;
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["failure"], "unreviewed refusal");
    assert_eq!(rows[0]["diagnostic"], "Expected an expression");
    assert_eq!(rows[1]["outcome"], "changed");
    assert_eq!(rows[2]["outcome"], "unchanged");
    assert_eq!(
        fs::read(work.join("copies/base/bad.ado"))?,
        b"generate x =\n"
    );
    assert_eq!(fs::read(work.join("change.do"))?, b"generate x=1\n");
    fs::remove_dir_all(work)?;
    Ok(())
}
