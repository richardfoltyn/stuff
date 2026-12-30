use anyhow::Result;
use std::path::Path;
use stuff_workspace::{
    FormatterSettings,
    configuration::Configuration,
    resolver::{
        ConfigurationTransformer, Project, Resolver, RootProject, StuffDiscoveryStrategy,
        project_file_at_path,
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
pub(crate) fn resolve(path: &Path) -> Result<Option<FormatterSettings>> {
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
        .filter(|file| !file.excluded_for(&resolver, |s| &s.formatter.exclude))
        .map(|file| resolver.resolve(file.path()).formatter.clone()))
}
