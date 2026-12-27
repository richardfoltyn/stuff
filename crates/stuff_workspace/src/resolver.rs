use crate::{
    Settings,
    configuration::Configuration,
    stuff_toml::{find_settings_toml, load_options, settings_toml},
};
use anyhow::{Context, Result, ensure};
use ignore::{WalkBuilder, WalkState};
use std::{
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    sync::Mutex,
};
use stuff_linter::settings::types::FilePattern;

#[derive(Debug)]
pub struct RootProject {
    pub strategy: StuffDiscoveryStrategy,
    pub project: Project,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StuffDiscoveryStrategy {
    Fixed,
    Hierarchical,
}

#[derive(Debug)]
pub struct Project {
    pub settings: Settings,
    config_path: Option<PathBuf>,
}

pub trait ConfigurationTransformer {
    fn transform(&self, configuration: Configuration) -> Configuration;
}

impl Project {
    /// # Errors
    /// Returns an error if the combined settings are invalid.
    pub fn resolve(
        configuration: Configuration,
        project_root: &Path,
        transformer: &dyn ConfigurationTransformer,
    ) -> Result<Self> {
        let settings = transformer
            .transform(configuration)
            .into_settings(project_root)?;
        Ok(Self {
            settings,
            config_path: None,
        })
    }

    #[must_use]
    pub fn config_path(&self) -> Option<&Path> {
        self.config_path.as_deref()
    }
}

#[derive(Clone, Copy)]
pub enum ConfigurationOrigin {
    UserSpecified,
    Ancestor,
}

/// Resolve each inherited layer at its own origin before applying CLI overrides.
///
/// # Errors
/// Returns an error for unreadable, cyclic or invalid configurations.
pub fn resolve_root_settings(
    path: &Path,
    transformer: &dyn ConfigurationTransformer,
    origin: ConfigurationOrigin,
) -> Result<Project> {
    let cwd = std::env::current_dir()?;
    let path = cwd.join(path);
    let mut next = Some(path.clone());
    let mut seen = HashSet::new();
    let mut configuration = Configuration::default();
    while let Some(file) = next {
        let file = file
            .canonicalize()
            .with_context(|| format!("Failed to load configuration {}", file.display()))?;
        ensure!(
            seen.insert(file.clone()),
            "Circular configuration detected at {}",
            file.display()
        );
        let parent = file.parent().context("Missing configuration directory")?;
        let root = match origin {
            ConfigurationOrigin::UserSpecified => &cwd,
            ConfigurationOrigin::Ancestor => parent,
        };
        let layer = Configuration::from_options(load_options(&file)?, root)?;
        next = layer.extend.as_ref().map(|extend| parent.join(extend));
        configuration = configuration.combine(layer);
    }
    let root = match origin {
        ConfigurationOrigin::UserSpecified => &cwd,
        ConfigurationOrigin::Ancestor => {
            path.parent().context("Missing configuration directory")?
        }
    };
    let mut project = Project::resolve(configuration, root, transformer)?;
    project.config_path = Some(path);
    Ok(project)
}

pub struct Resolver<'a> {
    root: &'a RootProject,
    projects: BTreeMap<PathBuf, Project>,
}

impl<'a> Resolver<'a> {
    #[must_use]
    pub fn new(root: &'a RootProject) -> Self {
        Self {
            root,
            projects: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn resolve(&self, path: &Path) -> &Settings {
        &self.resolve_with_path(path).settings
    }

    #[must_use]
    pub fn resolve_with_path(&self, path: &Path) -> &Project {
        path.ancestors()
            .find_map(|dir| self.projects.get(dir))
            .unwrap_or(&self.root.project)
    }

    fn discover(
        &mut self,
        path: &Path,
        ancestors: bool,
        transformer: &dyn ConfigurationTransformer,
    ) -> Result<()> {
        if self.root.strategy == StuffDiscoveryStrategy::Fixed {
            return Ok(());
        }
        let config = if ancestors {
            find_settings_toml(path)
        } else {
            settings_toml(path)
        };
        if let Some(config) = config {
            let directory = config.parent().context("Missing configuration directory")?;
            if !self.projects.contains_key(directory)
                && self.root.project.config_path() != Some(&config)
            {
                let project =
                    resolve_root_settings(&config, transformer, ConfigurationOrigin::Ancestor)?;
                self.projects.insert(directory.to_owned(), project);
            }
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum ResolvedFile {
    Root(PathBuf),
    Nested(PathBuf),
}

impl ResolvedFile {
    #[must_use]
    pub fn path(&self) -> &Path {
        match self {
            Self::Root(path) | Self::Nested(path) => path,
        }
    }

    #[must_use]
    pub fn is_root(&self) -> bool {
        matches!(self, Self::Root(_))
    }

    #[must_use]
    pub fn excluded(&self, settings: &Settings, patterns: &[FilePattern]) -> bool {
        (!self.is_root() || settings.file_resolver.force_exclude)
            && patterns.iter().any(|pattern| pattern.is_match(self.path()))
    }
}

/// Check an explicit input, including a virtual filename for stdin.
#[must_use]
pub fn project_file_at_path(path: &Path, resolver: &Resolver) -> bool {
    let settings = &resolver.resolve(path).file_resolver;
    !settings.force_exclude
        || !path
            .ancestors()
            .take_while(|dir| *dir != settings.project_root)
            .any(|candidate| settings.is_excluded(candidate))
}

/// Discover and deduplicate inputs before dispatching either command.
///
/// # Errors
/// Returns an error for inaccessible paths or invalid project settings.
pub fn project_files_in_path<'a>(
    paths: &[PathBuf],
    root: &'a RootProject,
    transformer: &(dyn ConfigurationTransformer + Sync),
) -> Result<(Vec<ResolvedFile>, Resolver<'a>)> {
    let mut resolver = Resolver::new(root);
    let mut files = BTreeMap::new();
    let mut directories = Vec::new();
    for input in paths {
        let path = input
            .canonicalize()
            .with_context(|| format!("Failed to resolve {}", input.display()))?;
        resolver.discover(&path, true, transformer)?;
        if !project_file_at_path(&path, &resolver) {
            continue;
        }
        if path.is_dir() {
            directories.push(path);
        } else {
            files.insert(path.clone(), ResolvedFile::Root(path));
        }
    }
    if let Some((first, rest)) = directories.split_first() {
        let mut builder = WalkBuilder::new(first);
        for dir in rest {
            builder.add(dir);
        }
        builder
            .standard_filters(root.project.settings.file_resolver.respect_gitignore)
            .hidden(false);
        let state = Mutex::new((&mut resolver, &mut files, None));
        builder.build_parallel().run(|| {
            Box::new(|result| {
                let mut state = state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let (resolver, files, error) = &mut *state;
                let step = || -> Result<WalkState> {
                    let entry = result?;
                    let path = entry.path();
                    if entry.depth() > 0 && resolver.resolve(path).file_resolver.is_excluded(path) {
                        return Ok(WalkState::Skip);
                    }
                    if entry.file_type().is_some_and(|ty| ty.is_dir()) {
                        resolver.discover(path, false, transformer)?;
                    } else if entry.file_type().is_some_and(|ty| ty.is_file())
                        && matches!(
                            path.extension().and_then(|ext| ext.to_str()),
                            Some("do" | "ado")
                        )
                    {
                        files
                            .entry(path.to_owned())
                            .or_insert_with(|| ResolvedFile::Nested(path.to_owned()));
                    }
                    Ok(WalkState::Continue)
                };
                step().unwrap_or_else(|err| {
                    *error = Some(err);
                    WalkState::Quit
                })
            })
        });
        if let (_, _, Some(error)) = state
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            return Err(error);
        }
    }
    Ok((files.into_values().collect(), resolver))
}
