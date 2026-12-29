//! Cache clean results only. Never replay a write, a patch or diagnostic text.
use crate::args::ConfigArguments;
use ruff_cache::{CacheKey, CacheKeyHasher};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    hash::{Hash, Hasher},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use stuff_linter::logging::LogLevel;
use stuff_stata_formatter::options::FormatOptions;
use stuff_workspace::{
    Settings,
    resolver::{ResolvedFile, Resolver},
};

pub(crate) const CACHE_DIR_NAME: &str = ".stuff_cache";
const VERSION: &str = env!("CARGO_PKG_VERSION");
// Bump when edits to parsing, linting or formatting can invalidate a clean
// result without changing the package version or any configuration setting.
const CACHE_REVISION: u32 = 10;
const DAY: u64 = 24 * 60 * 60;

fn hash(value: impl Hash) -> u64 {
    let mut state = CacheKeyHasher::new();
    value.hash(&mut state);
    state.finish()
}

// As in Ruff, display-only options never invalidate a clean result.
// Per-file ignores and alias restrictions are resolved before hashing
// the effective rule table in lint_path.
fn cache_key(settings: &Settings) -> u64 {
    let mut state = CacheKeyHasher::new();
    VERSION.cache_key(&mut state);
    CACHE_REVISION.cache_key(&mut state);
    settings.file_resolver.project_root.cache_key(&mut state);
    settings.linter.rules.hash(&mut state);
    let options = &settings.formatter.options;
    options.line_width().cache_key(&mut state);
    options.indent_width().cache_key(&mut state);
    options.indent_style().cache_key(&mut state);
    options.magic_trailing_semicolon().hash(&mut state);
    state.finish()
}

#[derive(Clone, Copy)]
pub(crate) struct FileCacheKey {
    id: u64,
    fingerprint: u64,
}

impl FileCacheKey {
    // Read content once in the caller, including on hits. Timestamps alone
    // miss same-size edits after a checkout or on coarse filesystems.
    pub(crate) fn new(
        file: &ResolvedFile,
        bytes: &[u8],
        mode: impl Hash,
        settings: impl Hash,
    ) -> Option<Self> {
        let metadata = file.target().metadata().ok()?;
        #[cfg(unix)]
        let permissions = std::os::unix::fs::PermissionsExt::mode(&metadata.permissions());
        #[cfg(not(unix))]
        let permissions = metadata.permissions().readonly();
        Some(Self {
            id: hash((file.path(), mode)),
            fingerprint: hash((
                file.target(),
                metadata.modified().ok()?,
                permissions,
                bytes,
                settings,
            )),
        })
    }
}

#[derive(Serialize, Deserialize)]
struct FileCache {
    fingerprint: u64,
    last_seen: u64,
}

pub(crate) struct Cache {
    path: PathBuf,
    files: BTreeMap<u64, FileCache>,
    changes: Mutex<Vec<FileCacheKey>>,
    hits: AtomicUsize,
    opened_at: u64,
}

impl Cache {
    fn open(settings: &Settings) -> io::Result<Self> {
        let dir = &settings.cache_dir;
        let key = cache_key(settings);
        let path = dir.join(VERSION).join(format!("stuff-{key:016x}"));
        check_cache_path(dir, &path)?;
        init(dir)?;
        let files = match fs::read(&path) {
            Ok(data) => serde_json::from_slice(&data).unwrap_or_default(),
            Err(err) if err.kind() == io::ErrorKind::NotFound => BTreeMap::new(),
            Err(err) => return Err(err),
        };
        Ok(Self {
            path,
            files,
            changes: Mutex::default(),
            hits: AtomicUsize::default(),
            opened_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        })
    }

    pub(crate) fn get(&self, key: FileCacheKey) -> bool {
        let Some(entry) = self.files.get(&key.id) else {
            return false;
        };
        if entry.fingerprint != key.fingerprint {
            return false;
        }
        // A later process can prune this shard without visiting this file.
        // Persist a hit at most once a day, even on runs with no misses.
        if self.opened_at.saturating_sub(entry.last_seen) >= DAY {
            self.update(key);
        }
        self.hits.fetch_add(1, Ordering::Relaxed);
        true
    }

    pub(crate) fn update(&self, key: FileCacheKey) {
        self.changes.lock().unwrap().push(key);
    }

    fn persist(mut self) -> io::Result<()> {
        let changes = self.changes.into_inner().unwrap();
        if changes.is_empty() {
            return Ok(());
        }
        let now = self.opened_at;
        self.files
            .retain(|_, entry| now.saturating_sub(entry.last_seen) <= 30 * DAY);
        for key in changes {
            self.files.insert(
                key.id,
                FileCache {
                    fingerprint: key.fingerprint,
                    last_seen: now,
                },
            );
        }
        // Competing writers can lose hits, but readers always see complete files.
        let temp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::File::create_new(&temp)?;
        let result = (|| {
            file.write_all(&serde_json::to_vec(&self.files)?)?;
            drop(file);
            fs::rename(&temp, &self.path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result
    }
}

/// Cache metadata includes a wildcard .gitignore. Check each cache-owned
/// component before creating anything so a link cannot hide project sources.
fn check_cache_path(dir: &Path, file: &Path) -> io::Result<()> {
    for path in [dir, &dir.join(VERSION), file] {
        match fs::symlink_metadata(path) {
            Ok(meta) if meta.is_symlink() => {
                return Err(io::Error::other(format!(
                    "Refusing to follow cache symlink {}",
                    path.display()
                )));
            }
            Ok(_) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => break,
            Err(err) => return Err(err),
        }
    }
    Ok(())
}

fn init(dir: &Path) -> io::Result<()> {
    let dedicated = !dir.exists() || dir.file_name().is_some_and(|name| name == CACHE_DIR_NAME);
    fs::create_dir_all(dir.join(VERSION))?;
    // A user-specified directory may already contain unrelated project files.
    if dedicated {
        for (name, data) in [
            (".gitignore", "# Automatically created by stuff.\n*\n"),
            (
                "CACHEDIR.TAG",
                "Signature: 8a477f597d28d172789f06886806bc55\n",
            ),
        ] {
            match fs::File::create_new(dir.join(name)) {
                Ok(mut file) => file.write_all(data.as_bytes())?,
                Err(err) if err.kind() == io::ErrorKind::AlreadyExists => (),
                Err(err) => return Err(err),
            }
        }
    }
    Ok(())
}

pub(crate) struct PackageCacheMap<'a> {
    caches: BTreeMap<&'a Path, Option<Cache>>,
    level: LogLevel,
}

impl<'a> PackageCacheMap<'a> {
    pub(crate) fn init(
        files: &[ResolvedFile],
        resolver: &'a Resolver,
        config: &ConfigArguments,
    ) -> Self {
        let mut caches = BTreeMap::new();
        let level = config.log_level;
        if !config.no_cache {
            for file in files {
                let settings = resolver.resolve(file.path());
                let root = settings.file_resolver.project_root.as_path();
                caches
                    .entry(root)
                    .or_insert_with(|| match Cache::open(settings) {
                        Ok(cache) => Some(cache),
                        Err(err) => {
                            if level >= LogLevel::Default {
                                eprintln!(
                                    "warning: Failed to initialize cache at {}: {err}",
                                    settings.cache_dir.display()
                                );
                            }
                            None
                        }
                    });
            }
        }
        Self { caches, level }
    }

    pub(crate) fn get(&self, settings: &Settings) -> Option<&Cache> {
        self.caches
            .get(settings.file_resolver.project_root.as_path())?
            .as_ref()
    }

    pub(crate) fn persist(self) {
        for cache in self.caches.into_values().flatten() {
            if self.level == LogLevel::Verbose {
                eprintln!(
                    "DEBUG Cache hits: {} ({})",
                    cache.hits.load(Ordering::Relaxed),
                    cache.path.display()
                );
            }
            if let Err(err) = cache.persist()
                && self.level >= LogLevel::Default
            {
                eprintln!("warning: Failed to write cache: {err}");
            }
        }
    }
}
