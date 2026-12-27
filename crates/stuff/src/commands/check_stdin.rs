use crate::{
    diagnostics::{Diagnostics, lint_stdin},
    stdin::{excluded, parrot_stdin, read_from_stdin},
};
use anyhow::Result;
use std::path::Path;
use stuff_linter::settings::flags::{FixMode, Noqa};
use stuff_workspace::resolver::RootProject;

pub(crate) fn check_stdin(
    path: Option<&Path>,
    root: &RootProject,
    noqa: Noqa,
    mode: FixMode,
) -> Result<Vec<Diagnostics>> {
    let settings = &root.project.settings;
    if excluded(path, root, &settings.linter.exclude) {
        if mode == FixMode::Apply {
            parrot_stdin()?;
        }
        return Ok(Vec::new());
    }
    Ok(vec![lint_stdin(
        path,
        read_from_stdin()?,
        &settings.linter,
        noqa,
        mode,
        settings.unsafe_fixes,
    )?])
}
