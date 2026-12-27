use crate::{
    args::ConfigArguments,
    diagnostics::{Diagnostics, lint_stdin},
    stdin::{discovery_root, parrot_stdin, read_from_stdin, resolve_stdin},
};
use anyhow::Result;
use std::path::Path;
use stuff_linter::settings::flags::{FixMode, Noqa};
use stuff_workspace::resolver::{Resolver, RootProject};

pub(crate) fn check_stdin(
    path: Option<&Path>,
    root: &RootProject,
    config: &ConfigArguments,
    noqa: Noqa,
    mode: FixMode,
) -> Result<Vec<Diagnostics>> {
    let fallback = discovery_root(path, root, config)?;
    let mut resolver = Resolver::new(fallback.as_ref().unwrap_or(root));
    let Some(file) = resolve_stdin(path, &mut resolver, config, |s| &s.linter.exclude)? else {
        if mode == FixMode::Apply {
            parrot_stdin()?;
        }
        return Ok(Vec::new());
    };
    Ok(vec![lint_stdin(
        path.map(|_| file.path()),
        read_from_stdin()?,
        &file.linter_settings(&resolver),
        noqa,
        mode,
        root.project.settings.unsafe_fixes,
    )?])
}
