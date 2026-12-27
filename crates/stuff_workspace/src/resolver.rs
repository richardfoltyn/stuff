use crate::{
    Settings,
    configuration::Configuration,
    stuff_toml::{find_settings_toml, load_options, settings_toml},
};
use anyhow::{Context, Result, bail, ensure};
use ignore::{WalkBuilder, WalkState};
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashSet},
    path::{Path, PathBuf},
    sync::Mutex,
};
use stuff_linter::{
    fs::normalize_path,
    registry::Rule,
    settings::{LinterSettings, types::FilePattern},
};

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

    fn explicit_target(
        &mut self,
        input: &Path,
        path: &Path,
        transformer: &dyn ConfigurationTransformer,
        errors: &mut BTreeMap<PathBuf, String>,
    ) -> Result<Option<PathBuf>> {
        self.discover(path, true, transformer)?;
        if !project_file_at_path(path, self) {
            return Ok(None);
        }
        let target = match input.canonicalize() {
            Ok(target) => target,
            Err(error) => {
                errors.insert(path.to_owned(), error.to_string());
                return Ok(None);
            }
        };
        if path != target {
            self.discover(&target, true, transformer)?;
            if is_excluded(&target, &self.resolve(&target).file_resolver) {
                return Ok(None);
            }
        }
        Ok(Some(target))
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
    /// Keep the requested path for configuration and diagnostics. Only use
    /// the canonical target for deduplication and filesystem operations.
    Alias {
        path: PathBuf,
        target: PathBuf,
        root: bool,
    },
}

impl ResolvedFile {
    fn nested(target: &Path, alias: Option<PathBuf>) -> Self {
        match alias {
            Some(path) => Self::Alias {
                path,
                target: target.to_owned(),
                root: false,
            },
            None => Self::Nested(target.to_owned()),
        }
    }

    fn explicit(path: PathBuf, target: PathBuf) -> Self {
        if path == target {
            Self::Root(path)
        } else {
            Self::Alias {
                path,
                target,
                root: true,
            }
        }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        match self {
            Self::Root(path) | Self::Nested(path) | Self::Alias { path, .. } => path,
        }
    }

    #[must_use]
    pub fn target(&self) -> &Path {
        match self {
            Self::Alias { target, .. } => target,
            _ => self.path(),
        }
    }

    #[must_use]
    pub fn is_root(&self) -> bool {
        matches!(self, Self::Root(_) | Self::Alias { root: true, .. })
    }

    #[must_use]
    pub fn excluded(&self, settings: &Settings, patterns: &[FilePattern]) -> bool {
        (!self.is_root() || settings.file_resolver.force_exclude)
            && patterns.iter().any(|pattern| pattern.is_match(self.path()))
    }

    #[must_use]
    pub fn excluded_for(
        &self,
        resolver: &Resolver,
        patterns: fn(&Settings) -> &[FilePattern],
    ) -> bool {
        let settings = resolver.resolve(self.path());
        if self.excluded(settings, patterns(settings)) {
            return true;
        }
        if let Self::Alias { target, .. } = self {
            let settings = resolver.resolve(target);
            return patterns(settings)
                .iter()
                .any(|pattern| pattern.is_match(target));
        }
        false
    }

    /// A link must not re-enable a rule or auto-fix disabled on its target.
    #[must_use]
    pub fn linter_settings<'a>(&self, resolver: &'a Resolver) -> Cow<'a, LinterSettings> {
        let settings = &resolver.resolve(self.path()).linter;
        let Self::Alias { target, .. } = self else {
            return Cow::Borrowed(settings);
        };
        let target_rules = resolver.resolve(target).linter.rules_for_path(target);
        let mut settings = settings.clone();
        for &rule in Rule::ALL {
            if !target_rules.enabled(rule) {
                settings.rules.disable(rule);
            } else if settings.rules.enabled(rule) && !target_rules.should_fix(rule) {
                settings.rules.enable(rule, false);
            }
        }
        Cow::Owned(settings)
    }
}

/// Check an explicit input, including a virtual filename for stdin.
#[must_use]
pub fn project_file_at_path(path: &Path, resolver: &Resolver) -> bool {
    let settings = &resolver.resolve(path).file_resolver;
    !settings.force_exclude || !is_excluded(path, settings)
}

fn is_excluded(path: &Path, settings: &crate::settings::FileResolverSettings) -> bool {
    path.ancestors()
        .take_while(|dir| *dir != settings.project_root)
        .any(|candidate| settings.is_excluded(candidate))
}

/// Directory traversal uses real roots. Recover the requested name for children
/// of explicitly supplied links, without canonicalizing each directory entry.
fn directory_alias(
    aliases: &BTreeMap<PathBuf, PathBuf>,
    path: &Path,
    depth: usize,
) -> Option<PathBuf> {
    if aliases.is_empty() {
        return None;
    }
    let root = path.ancestors().nth(depth)?;
    Some(aliases.get(root)?.join(path.strip_prefix(root).ok()?))
}

/// Keep path-specific errors alongside usable inputs. Invalid configuration
/// still aborts discovery before any source file can be changed.
pub struct ProjectFiles<'a> {
    pub files: Vec<ResolvedFile>,
    pub resolver: Resolver<'a>,
    pub errors: BTreeMap<PathBuf, String>,
}

impl<'a> ProjectFiles<'a> {
    /// Require complete discovery for commands without a diagnostic stream.
    ///
    /// # Errors
    /// Returns the first path-specific error in filename order.
    pub fn into_files(self) -> Result<(Vec<ResolvedFile>, Resolver<'a>)> {
        if let Some((path, message)) = self.errors.first_key_value() {
            bail!("Failed to resolve {}: {message}", path.display());
        }
        Ok((self.files, self.resolver))
    }
}

fn walk_error_path(error: &ignore::Error) -> Option<&Path> {
    match error {
        ignore::Error::WithPath { path, .. } => Some(path),
        ignore::Error::WithDepth { err, .. } | ignore::Error::WithLineNumber { err, .. } => {
            walk_error_path(err)
        }
        _ => None,
    }
}

/// Discover and deduplicate inputs before dispatching either command.
///
/// # Errors
/// Returns an error for invalid project settings or a global traversal failure.
pub fn project_files_in_path<'a>(
    paths: &[PathBuf],
    root: &'a RootProject,
    transformer: &(dyn ConfigurationTransformer + Sync),
) -> Result<ProjectFiles<'a>> {
    let mut resolver = Resolver::new(root);
    let mut files = BTreeMap::new();
    let mut directories = BTreeMap::new();
    let mut errors = BTreeMap::new();
    let cwd = std::env::current_dir()?;
    for input in paths {
        let path = normalize_path(&cwd.join(input));
        let Some(target) = resolver.explicit_target(input, &path, transformer, &mut errors)? else {
            continue;
        };
        if target.is_dir() {
            directories.entry(target).or_insert(path);
        } else {
            files
                .entry(target.clone())
                .or_insert_with(|| ResolvedFile::explicit(path, target));
        }
    }
    let mut roots = directories.keys();
    if let Some(first) = roots.next() {
        let mut builder = WalkBuilder::new(first);
        for dir in roots {
            builder.add(dir);
        }
        directories.retain(|target, path| target != path);
        builder
            .standard_filters(root.project.settings.file_resolver.respect_gitignore)
            .hidden(false);
        let state = Mutex::new((&mut resolver, &mut files, &mut errors, None));
        builder.build_parallel().run(|| {
            Box::new(|result| {
                let mut state = state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let (resolver, files, errors, error) = &mut *state;
                let step = || -> Result<WalkState> {
                    let entry = match result {
                        Ok(entry) => entry,
                        Err(err) => {
                            if let (Some(path), Some(cause)) =
                                (walk_error_path(&err), err.io_error())
                            {
                                errors.insert(path.to_owned(), cause.to_string());
                                return Ok(WalkState::Continue);
                            }
                            return Err(err.into());
                        }
                    };
                    let path = entry.path();
                    let alias = directory_alias(&directories, path, entry.depth());
                    if entry.depth() > 0 && resolver.resolve(path).file_resolver.is_excluded(path) {
                        return Ok(WalkState::Skip);
                    }
                    if let Some(alias) = &alias
                        && entry.depth() > 0
                        && resolver.resolve(alias).file_resolver.is_excluded(alias)
                    {
                        return Ok(WalkState::Skip);
                    }
                    if entry.file_type().is_some_and(|ty| ty.is_dir()) {
                        resolver.discover(path, false, transformer)?;
                        if let Some(alias) = &alias {
                            resolver.discover(alias, false, transformer)?;
                        }
                    } else if entry.file_type().is_some_and(|ty| ty.is_file())
                        && matches!(
                            path.extension().and_then(|ext| ext.to_str()),
                            Some("do" | "ado")
                        )
                    {
                        files
                            .entry(path.to_owned())
                            .or_insert_with(|| ResolvedFile::nested(path, alias));
                    }
                    Ok(WalkState::Continue)
                };
                step().unwrap_or_else(|err| {
                    *error = Some(err);
                    WalkState::Quit
                })
            })
        });
        if let (_, _, _, Some(error)) = state
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            return Err(error);
        }
    }
    let mut files: Vec<_> = files.into_values().collect();
    files.sort_unstable_by(|a, b| a.path().cmp(b.path()));
    Ok(ProjectFiles {
        files,
        resolver,
        errors,
    })
}
