use std::fmt;

use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct VersionInfo {
    version: &'static str,
    commit_info: Option<()>,
}

impl fmt::Display for VersionInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.version)
    }
}

pub(crate) fn version() -> VersionInfo {
    VersionInfo {
        version: env!("CARGO_PKG_VERSION"),
        commit_info: None,
    }
}
