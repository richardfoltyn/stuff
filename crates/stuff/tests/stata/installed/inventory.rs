//! Discover the official BASE library and other sources shipped with Stata.
use super::super::Runner;
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

#[derive(Default)]
pub(super) struct Inventory {
    pub files: BTreeMap<String, PathBuf>,
    pub unsupported: BTreeMap<String, usize>,
}

pub(super) fn discover(runner: &mut Runner) -> Result<Inventory> {
    let dir = runner.work.join("discovery");
    fs::create_dir(&dir)?;
    runner.batch(
        &dir,
        r#"file open roots using roots.txt, write text
file write roots "`c(sysdir_stata)'" _n "`c(sysdir_base)'" _n
file write roots "`original_site'" _n "`original_plus'" _n
file write roots "`original_personal'" _n "`original_oldplace'" _n
file write roots "complete" _n
file close roots"#,
    )?;
    let paths = fs::read_to_string(dir.join("roots.txt"))?;
    let lines: Vec<_> = paths.lines().collect();
    let [stata, base, site, plus, personal, oldplace, "complete"] = lines.as_slice() else {
        bail!("incomplete Stata directory inventory");
    };
    let root = |path: &str| -> Result<PathBuf> {
        let path = Path::new(path);
        ensure!(
            path.is_absolute() && path.is_dir(),
            "invalid Stata root {}",
            path.display()
        );
        let root = path.canonicalize()?;
        ensure!(
            root.parent().is_some() && !dir.starts_with(&root),
            "unsafe Stata root {}",
            root.display()
        );
        Ok(root)
    };
    let stata = root(stata)?;
    let base = root(base)?;
    ensure!(
        runner.executable.starts_with(&stata),
        "STATA does not contain the executable"
    );
    let mut excluded = Vec::new();
    for path in [site, plus, personal, oldplace] {
        let path = Path::new(path);
        // Stata may report ~/ado even with the batch process's temporary
        // HOME. Exclude the caller's actual ado tree, including aliases.
        let path = if let Ok(relative) = path.strip_prefix("~") {
            std::env::home_dir()
                .context("missing user home")?
                .join(relative)
        } else {
            dir.join(path)
        };
        if path.try_exists()? {
            excluded.push(path.canonicalize()?);
        }
    }
    scan(&stata, &base, &excluded)
}

fn scan(stata: &Path, base: &Path, excluded: &[PathBuf]) -> Result<Inventory> {
    ensure!(!stata.starts_with(base), "BASE contains STATA");
    let mut inventory = Inventory::default();
    for (prefix, root) in [("base", base), ("stata", stata)] {
        ensure!(
            !excluded.iter().any(|path| root.starts_with(path)),
            "excluded Stata root {}",
            root.display()
        );
        // BASE may be outside the installation. Walk it exactly once under
        // the same key in both layouts. WalkDir skips child symlinks.
        let entries = WalkDir::new(root).into_iter().filter_entry(|entry| {
            (root == base || entry.path() != base)
                && !excluded.iter().any(|path| path == entry.path())
        });
        for entry in entries {
            let entry = entry?;
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.into_path();
            let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
                continue;
            };
            let ext = ext.to_ascii_lowercase();
            match ext.as_str() {
                "ado" | "do" => {
                    let name = path
                        .strip_prefix(root)?
                        .to_str()
                        .context("non-UTF-8 Stata path")?;
                    let key = format!("{prefix}/{}", name.replace(std::path::MAIN_SEPARATOR, "/"));
                    ensure!(
                        inventory.files.insert(key, path).is_none(),
                        "duplicate source"
                    );
                }
                "mata" | "matah" | "class" => {
                    *inventory.unsupported.entry(format!(".{ext}")).or_default() += 1;
                }
                _ => {}
            }
        }
        ensure!(!inventory.files.is_empty(), "no Stata sources in BASE");
    }
    Ok(inventory)
}

#[test]
fn nested_and_external_base_are_counted_once() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("stuff-inventory-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let stata = dir.join("Stata Home");
    let base = stata.join("ado/base");
    let site = stata.join("other/site");
    let personal = base.join("personal");
    for path in [&base.join("s"), &site, &personal] {
        fs::create_dir_all(path)?;
    }
    fs::write(stata.join("example.DO"), "")?;
    fs::write(base.join("s/sum.ado"), "")?;
    fs::write(base.join("s/sum.mata"), "")?;
    fs::write(site.join("site.ado"), "")?;
    fs::write(personal.join("user.do"), "")?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&base, stata.join("alias"))?;
        std::os::unix::fs::symlink(site.join("site.ado"), stata.join("alias.ado"))?;
    }
    let nested = scan(&stata, &base, &[site.clone(), personal])?;
    assert_eq!(
        nested.files.keys().collect::<Vec<_>>(),
        ["base/s/sum.ado", "stata/example.DO"]
    );
    assert_eq!(
        nested.unsupported,
        BTreeMap::from([(".mata".to_owned(), 1)])
    );
    let external = dir.join("external");
    fs::rename(&base, &external)?;
    let split = scan(&stata, &external, &[site, external.join("personal")])?;
    assert_eq!(split.files["base/s/sum.ado"], external.join("s/sum.ado"));
    assert!(nested.files.keys().eq(split.files.keys()));
    assert_eq!(nested.unsupported, split.unsupported);
    fs::remove_dir_all(dir)?;
    Ok(())
}
