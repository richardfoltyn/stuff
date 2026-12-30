use crate::{cache::CACHE_DIR_NAME, fs::relativize_path};
use anyhow::Result;
use std::io::{self, Write};
use stuff_linter::logging::LogLevel;
use walkdir::WalkDir;

pub(crate) fn clean(level: LogLevel) -> Result<()> {
    let mut stderr = io::stderr().lock();
    let mut entries = WalkDir::new(std::env::current_dir()?)
        .min_depth(1)
        .into_iter();
    while let Some(entry) = entries.next() {
        let Ok(entry) = entry else { continue };
        if entry.file_type().is_dir() && entry.file_name() == CACHE_DIR_NAME {
            entries.skip_current_dir();
            if level >= LogLevel::Default {
                writeln!(
                    stderr,
                    "Removing cache at: {}",
                    relativize_path(entry.path())
                )?;
            }
            std::fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(())
}
