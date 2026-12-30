pub(crate) mod add_noqa;
pub(crate) mod check;
pub(crate) mod check_stdin;
pub(crate) mod clean;
pub(crate) mod config;
pub(crate) mod format;
pub(crate) mod format_stdin;
pub(crate) mod linter;
pub(crate) mod rule;
pub(crate) mod server;
pub(crate) mod show_files;
pub(crate) mod show_settings;
pub(crate) mod skills;
pub(crate) mod version;

/// Catch an unwind only within a single file's worker. Return the failure to
/// the ordinary per-path reporter so independent outcomes are still rendered.
fn catch_panic<T>(run: impl FnOnce() -> T + std::panic::UnwindSafe) -> anyhow::Result<T> {
    std::panic::catch_unwind(run).map_err(|error| {
        let message = error
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| error.downcast_ref::<&str>().copied())
            .unwrap_or("unknown panic");
        anyhow::anyhow!("Internal error: {message}")
    })
}
