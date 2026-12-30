use anyhow::Result;
use std::path::Path;
use stuff_workspace::{
    FormatterSettings,
    configuration::Configuration,
    resolver::{ConfigurationTransformer, Resolver, RootProject, project_file_at_path},
};

struct NoOverrides;

impl ConfigurationTransformer for NoOverrides {
    fn transform(&self, configuration: Configuration) -> Configuration {
        configuration
    }
}

/// Rediscover on each request so edits to project and inherited settings take
/// effect even in clients that do not send file watch notifications.
pub(crate) fn resolve(path: &Path) -> Result<Option<FormatterSettings>> {
    let mut root = RootProject::discover(Some(path), &NoOverrides)?;
    if root.needs_cwd_fallback(path) {
        root = RootProject::discover(None, &NoOverrides)?;
    }
    let mut resolver = Resolver::new(&root);
    Ok(project_file_at_path(path, &mut resolver, &NoOverrides)?
        .filter(|file| !file.excluded_for(&resolver, |s| &s.formatter.exclude))
        .map(|file| resolver.resolve(file.path()).formatter.clone()))
}
