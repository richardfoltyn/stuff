use anyhow::Result;
use std::path::Path;
use stuff_linter::settings::{LinterSettings, types::UnsafeFixes};
use stuff_workspace::{
    FormatterSettings,
    configuration::Configuration,
    resolver::{
        ConfigurationTransformer, Project, ResolvedFile, Resolver, RootProject,
        StuffDiscoveryStrategy, project_file_at_path,
    },
};

struct NoOverrides;

impl ConfigurationTransformer for NoOverrides {
    fn transform(&self, configuration: Configuration) -> Configuration {
        configuration
    }
}

/// Rediscover on each request so edits to project and inherited settings take
/// effect even in clients that do not send file watch notifications.
fn resolve<T>(
    path: &Path,
    settings: impl FnOnce(&ResolvedFile, &Resolver) -> Option<T>,
) -> Result<Option<T>> {
    // Discover the document and its symlink target independently. Neither
    // should inherit settings from the server's working directory by default.
    let root = RootProject {
        strategy: StuffDiscoveryStrategy::Hierarchical,
        project: Project::resolve(
            Configuration::default(),
            path.parent().unwrap_or(path),
            &NoOverrides,
        )?,
    };
    let mut resolver = Resolver::new(&root, &NoOverrides)?;
    Ok(project_file_at_path(path, &mut resolver, &NoOverrides)?
        .and_then(|file| settings(&file, &resolver)))
}

pub(crate) fn formatter(path: &Path) -> Result<Option<FormatterSettings>> {
    resolve(path, |file, resolver| {
        (!file.excluded_for(resolver, |s| &s.formatter.exclude))
            .then(|| resolver.resolve(file.path()).formatter.clone())
    })
}

pub(crate) fn linter(path: &Path) -> Result<Option<(LinterSettings, UnsafeFixes)>> {
    resolve(path, |file, resolver| {
        (!file.excluded_for(resolver, |s| &s.linter.exclude)).then(|| {
            (
                file.linter_settings(resolver).into_owned(),
                resolver.resolve(file.path()).unsafe_fixes,
            )
        })
    })
}
