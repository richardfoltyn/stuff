use crate::{
    Settings,
    configuration::Configuration,
    stuff_toml::{find_settings_toml, load_options, settings_toml},
};
use anyhow::{Context, Result, bail, ensure};
use ignore::{WalkBuilder, WalkState};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, HashSet},
    path::{Path, PathBuf},
    sync::Mutex,
};
use stuff_linter::{
    fs::{matches_target, normalize_path, path_for_match},
    registry::Rule,
    settings::{LinterSettings, types::FilePattern},
};

#[derive(Debug)]
pub struct RootProject {
    pub strategy: StuffDiscoveryStrategy,
    pub project: Project,
}

impl RootProject {
    /// Discover a project for an editor buffer or stdin, including new files.
    ///
    /// # Errors
    /// Returns an error if the directory or configuration is inaccessible or invalid.
    pub fn discover(
        path: Option<&Path>,
        transformer: &dyn ConfigurationTransformer,
    ) -> Result<Self> {
        let cwd = std::env::current_dir()?;
        let start = path.map_or_else(|| cwd.clone(), |path| normalize_path(&cwd.join(path)));
        let project = if let Some(config) = find_settings_toml(&start) {
            resolve_root_settings(&config, transformer, ConfigurationOrigin::Ancestor)?
        } else {
            Project::resolve(Configuration::default(), &cwd, transformer)?
        };
        Ok(Self {
            strategy: StuffDiscoveryStrategy::Hierarchical,
            project,
        })
    }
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

    fn config_directory(&self) -> Option<Cow<'_, Path>> {
        self.config_path()
            .and_then(Path::parent)
            .map(path_for_match)
    }

    fn matches_exclusion(&self, path: &Path, patterns: &[FilePattern]) -> bool {
        if patterns.is_empty() {
            return false;
        }
        // An explicit --config resolves patterns relative to the working
        // directory. Outside it, bound the search at the config directory
        // if possible, otherwise check just the leaf.
        let path = path_for_match(path);
        let project_root = path_for_match(&self.settings.file_resolver.project_root);
        let config_dir = self.config_directory();
        let root = if path.starts_with(&project_root) {
            Some(project_root.as_ref())
        } else {
            config_dir
                .as_deref()
                .filter(|root| path.starts_with(root))
                .or_else(|| path.parent())
        };
        path.ancestors()
            .take_while(|&candidate| Some(candidate) != root)
            .any(|candidate| patterns.iter().any(|pattern| pattern.is_match(candidate)))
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
    let path = normalize_path(&cwd.join(path));
    let mut next = Some(path.clone());
    let mut seen = HashSet::new();
    let mut configuration = Configuration::default();
    while let Some(file) = next {
        // A linked config inherits the directory of its lexical name. Use
        // the canonical identity only to detect cycles through other links.
        let identity = dunce::canonicalize(&file)
            .with_context(|| format!("Failed to load configuration {}", file.display()))?;
        ensure!(
            seen.insert(identity),
            "Circular configuration detected at {}",
            file.display()
        );
        let parent = file.parent().context("Missing configuration directory")?;
        let root = match origin {
            ConfigurationOrigin::UserSpecified => &cwd,
            ConfigurationOrigin::Ancestor => parent,
        };
        let layer = Configuration::from_options(load_options(&file)?, root)?;
        next = layer
            .extend
            .as_ref()
            .map(|extend| normalize_path(&parent.join(extend)));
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
    fallback: Option<Project>,
    projects: BTreeMap<PathBuf, Project>,
}

impl<'a> Resolver<'a> {
    /// # Errors
    /// Returns an error if the working directory or default settings are invalid.
    pub fn new(root: &'a RootProject, transformer: &dyn ConfigurationTransformer) -> Result<Self> {
        // A discovered configuration only governs its own tree. Other paths,
        // including symlink targets, inherit just the command-line overrides.
        let fallback = if root.strategy == StuffDiscoveryStrategy::Hierarchical
            && root.project.config_path().is_some()
        {
            Some(Project::resolve(
                Configuration::default(),
                &std::env::current_dir()?,
                transformer,
            )?)
        } else {
            None
        };
        Ok(Self {
            root,
            fallback,
            projects: BTreeMap::new(),
        })
    }

    #[must_use]
    pub fn resolve(&self, path: &Path) -> &Settings {
        &self.resolve_with_path(path).settings
    }

    #[must_use]
    pub fn resolve_with_path(&self, path: &Path) -> &Project {
        // Unnamed stdin ("-") uses the invocation's settings.
        if !path.is_absolute() || (self.projects.is_empty() && self.fallback.is_none()) {
            return &self.root.project;
        }
        let invocation = self.root.project.config_directory();
        path_for_match(path)
            .ancestors()
            .find_map(|dir| {
                if Some(dir) == invocation.as_deref() {
                    Some(&self.root.project)
                } else {
                    self.projects.get(dir)
                }
            })
            .or(self.fallback.as_ref())
            .unwrap_or(&self.root.project)
    }

    fn explicit_target(
        &mut self,
        input: &Path,
        path: &Path,
        transformer: &dyn ConfigurationTransformer,
        errors: &mut BTreeMap<PathBuf, String>,
        excluded: &mut HashSet<PathBuf>,
    ) -> Result<Option<PathBuf>> {
        self.discover(path, true, transformer)?;
        if !self.included(path) {
            if let Ok(target) = dunce::canonicalize(input) {
                excluded.insert(target);
            }
            return Ok(None);
        }
        let target = match dunce::canonicalize(input) {
            Ok(target) => target,
            Err(error) => {
                errors.insert(path.to_owned(), error.to_string());
                return Ok(None);
            }
        };
        if self.excluded_target(path, &target, transformer)? {
            excluded.insert(target);
            return Ok(None);
        }
        Ok(Some(target))
    }

    fn included(&self, path: &Path) -> bool {
        let project = self.resolve_with_path(path);
        let settings = &project.settings.file_resolver;
        !settings.force_exclude || !project.matches_exclusion(path, &settings.exclude)
    }

    fn respect_gitignore<'p>(
        &self,
        target: &Path,
        names: impl IntoIterator<Item = &'p PathBuf>,
    ) -> bool {
        // A link can't relax the target's restrictions. A Windows verbatim
        // prefix alone doesn't introduce another project, though.
        let mut check_target = true;
        for name in names {
            if self.resolve(name).file_resolver.respect_gitignore {
                return true;
            }
            check_target &= !matches_target(name, target);
        }
        check_target && self.resolve(target).file_resolver.respect_gitignore
    }

    fn excluded_target(
        &mut self,
        path: &Path,
        target: &Path,
        transformer: &dyn ConfigurationTransformer,
    ) -> Result<bool> {
        if matches_target(path, target) {
            return Ok(false);
        }
        self.discover(target, true, transformer)?;
        let project = self.resolve_with_path(target);
        Ok(project.matches_exclusion(target, &project.settings.file_resolver.exclude))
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
            let directory =
                path_for_match(config.parent().context("Missing configuration directory")?);
            if !self.projects.contains_key(directory.as_ref())
                && self.root.project.config_directory().as_deref() != Some(directory.as_ref())
            {
                let project =
                    resolve_root_settings(&config, transformer, ConfigurationOrigin::Ancestor)?;
                self.projects.insert(directory.into_owned(), project);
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
        additional: Vec<(PathBuf, bool)>,
    },
}

impl ResolvedFile {
    fn from_candidates(target: PathBuf, paths: BTreeMap<PathBuf, bool>) -> Self {
        // Prefer explicitly named files, then lexical order. This selects
        // a diagnostic path, never a winner among conflicting permissions.
        if paths.is_empty() {
            return Self::Nested(target);
        }
        let mut paths: Vec<_> = paths.into_iter().collect();
        paths.sort_by_key(|(_, root)| !root);
        let (path, root) = paths.remove(0);
        if paths.is_empty() && matches_target(&path, &target) {
            if root {
                Self::Root(path)
            } else {
                Self::Nested(path)
            }
        } else {
            Self::Alias {
                path,
                target,
                root,
                additional: paths,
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
    pub fn excluded_for(
        &self,
        resolver: &Resolver,
        patterns: fn(&Settings) -> &[FilePattern],
    ) -> bool {
        let excluded = |path: &Path, root: bool| {
            let project = resolver.resolve_with_path(path);
            let settings = &project.settings;
            (!root || settings.file_resolver.force_exclude)
                && project.matches_exclusion(path, patterns(settings))
        };
        if excluded(self.path(), self.is_root()) {
            return true;
        }
        if let Self::Alias {
            target, additional, ..
        } = self
        {
            return additional.iter().any(|(path, root)| excluded(path, *root))
                || excluded(target, false);
        }
        false
    }

    /// Distinct names imposing restrictions in addition to the reported path.
    pub fn other_paths(&self) -> impl Iterator<Item = &Path> {
        let additional: &[(PathBuf, bool)] = match self {
            Self::Alias { additional, .. } => additional,
            _ => &[],
        };
        let target = self.target();
        (!matches_target(self.path(), target))
            .then_some(target)
            .into_iter()
            .chain(
                additional
                    .iter()
                    .map(|(path, _)| path.as_path())
                    .filter(move |&path| !matches_target(path, target)),
            )
    }

    /// A link must not re-enable a rule or auto-fix disabled on its target.
    #[must_use]
    pub fn linter_settings<'a>(&self, resolver: &'a Resolver) -> Cow<'a, LinterSettings> {
        let settings = &resolver.resolve(self.path()).linter;
        let Self::Alias { .. } = self else {
            return Cow::Borrowed(settings);
        };
        let mut settings = settings.clone();
        for path in self.other_paths() {
            let rules = resolver.resolve(path).linter.rules_for_path(path);
            for &rule in Rule::ALL {
                if !rules.enabled(rule) {
                    settings.rules.disable(rule);
                } else if settings.rules.enabled(rule) && !rules.should_fix(rule) {
                    settings.rules.enable(rule, false);
                }
            }
        }
        Cow::Owned(settings)
    }
}

/// Resolve an explicit stdin filename. Absent virtual files use only the
/// lexical policy. Existing links also inherit restrictions from the target.
///
/// # Errors
/// Returns an error when a target or project configuration cannot be read.
pub fn project_file_at_path(
    input: &Path,
    resolver: &mut Resolver,
    transformer: &dyn ConfigurationTransformer,
) -> Result<Option<ResolvedFile>> {
    let path = normalize_path(&std::path::absolute(input)?);
    resolver.discover(&path, true, transformer)?;
    if !resolver.included(&path) {
        return Ok(None);
    }
    let target = match dunce::canonicalize(input) {
        Ok(target) => target,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Some(ResolvedFile::Root(path)));
        }
        Err(error) => return Err(error.into()),
    };
    if resolver.excluded_target(&path, &target, transformer)? {
        return Ok(None);
    }
    Ok(Some(ResolvedFile::from_candidates(
        target,
        BTreeMap::from([(path, true)]),
    )))
}

type Directories = BTreeMap<PathBuf, BTreeSet<PathBuf>>;
type Candidates = BTreeMap<PathBuf, BTreeMap<PathBuf, bool>>;

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct WalkOptions {
    respect_gitignore: bool,
    // Keep the original root's display policy when a subtree starts a new walk.
    direct: bool,
}

type Walks = BTreeMap<WalkOptions, BTreeSet<PathBuf>>;

struct Walk<'a> {
    options: WalkOptions,
    aliases: &'a Directories,
    excluded: &'a HashSet<PathBuf>,
}

/// A real directory may be reached both through an ancestor and through
/// several named links. Apply all those names even on the first visit so
/// skipping an excluded subtree through one name can't expose it through another.
fn visit_entry(
    entry: &ignore::DirEntry,
    walk: &Walk,
    pending: &mut Walks,
    resolver: &mut Resolver,
    files: &mut Candidates,
    transformer: &dyn ConfigurationTransformer,
) -> Result<WalkState> {
    let path = entry.path();
    if walk.excluded.contains(path) {
        return Ok(WalkState::Skip);
    }
    let mut names = Vec::new();
    if !walk.aliases.is_empty() {
        for root in path.ancestors() {
            if let Some(paths) = walk.aliases.get(root) {
                let relative = path.strip_prefix(root)?;
                names.extend(
                    paths
                        .iter()
                        .filter(|p| !matches_target(p, root))
                        .map(|p| p.join(relative)),
                );
            }
        }
    }
    if entry.depth() > 0
        && std::iter::once(path)
            .chain(names.iter().map(PathBuf::as_path))
            .any(|name| resolver.resolve(name).file_resolver.is_excluded(name))
    {
        return Ok(WalkState::Skip);
    }
    if entry.file_type().is_some_and(|ty| ty.is_dir()) {
        resolver.discover(path, false, transformer)?;
        for name in &names {
            resolver.discover(name, false, transformer)?;
        }
        // Ignore filters are fixed for the lifetime of a walker. Switch
        // before it filters any of this project's children.
        let respect_gitignore = resolver.respect_gitignore(path, &names);
        if respect_gitignore != walk.options.respect_gitignore {
            let options = WalkOptions {
                respect_gitignore,
                ..walk.options
            };
            pending.entry(options).or_default().insert(path.to_owned());
            return Ok(WalkState::Skip);
        }
    } else if entry.file_type().is_some_and(|ty| ty.is_file())
        && matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("do" | "ado")
        )
    {
        let paths = files.entry(path.to_owned()).or_default();
        // The common case needs no second path or per-file map allocation.
        // Keep the explicit entry if the same path was also a named input.
        if walk.options.direct && (!paths.is_empty() || !names.is_empty()) {
            paths.entry(path.to_owned()).or_insert(false);
        }
        for name in names {
            paths.entry(name).or_insert(false);
        }
    }
    Ok(WalkState::Continue)
}

/// Keep path-specific errors alongside usable inputs. Invalid configuration
/// still aborts discovery before any source file can be changed.
pub struct ProjectFiles<'a> {
    pub files: Vec<ResolvedFile>,
    pub resolver: Resolver<'a>,
    pub errors: BTreeMap<PathBuf, String>,
}

impl<'a> ProjectFiles<'a> {
    /// List usable inputs even when a sibling path is missing. Do not
    /// overwrite an existing report if discovery produced only errors.
    ///
    /// # Errors
    /// Returns the first path-specific error in filename order.
    pub fn into_files(self) -> Result<(Vec<ResolvedFile>, Resolver<'a>)> {
        if self.files.is_empty()
            && let Some((path, message)) = self.errors.first_key_value()
        {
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
    let mut resolver = Resolver::new(root, transformer)?;
    let mut files = Candidates::new();
    let mut directories = Directories::new();
    let mut excluded = HashSet::new();
    let mut errors = BTreeMap::new();
    let cwd = std::env::current_dir()?;
    for input in paths {
        let path = normalize_path(&cwd.join(input));
        let Some(target) =
            resolver.explicit_target(input, &path, transformer, &mut errors, &mut excluded)?
        else {
            continue;
        };
        if target.is_dir() {
            directories.entry(target).or_default().insert(path);
        } else {
            files.entry(target).or_default().insert(path, true);
        }
    }
    let mut pending = Walks::new();
    directories.retain(|target, paths| {
        let options = WalkOptions {
            respect_gitignore: resolver.respect_gitignore(target, paths.iter()),
            direct: paths.iter().any(|path| matches_target(path, target)),
        };
        pending.entry(options).or_default().insert(target.clone());
        paths.len() > 1 || !options.direct
    });
    while let Some((options, mut roots)) = pending.pop_first()
        && let Some(first) = roots.pop_first()
    {
        let walk = Walk {
            options,
            aliases: &directories,
            excluded: &excluded,
        };
        let mut builder = WalkBuilder::new(first);
        for dir in roots {
            builder.add(dir);
        }
        builder
            .standard_filters(options.respect_gitignore)
            .hidden(false);
        let state = Mutex::new((&mut resolver, &mut files, &mut errors, &mut pending, None));
        builder.build_parallel().run(|| {
            Box::new(|result| {
                let mut state = state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let (resolver, files, errors, pending, error) = &mut *state;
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
                    visit_entry(&entry, &walk, pending, resolver, files, transformer)
                };
                step().unwrap_or_else(|err| {
                    *error = Some(err);
                    WalkState::Quit
                })
            })
        });
        if let (_, _, _, _, Some(error)) = state
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            return Err(error);
        }
    }
    let mut files: Vec<_> = files
        .into_iter()
        .filter(|(target, _)| !excluded.contains(target))
        .map(|(target, paths)| ResolvedFile::from_candidates(target, paths))
        .collect();
    files.sort_unstable_by(|a, b| a.path().cmp(b.path()));
    Ok(ProjectFiles {
        files,
        resolver,
        errors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct NoOpTransformer;

    impl ConfigurationTransformer for NoOpTransformer {
        fn transform(&self, configuration: Configuration) -> Configuration {
            configuration
        }
    }

    #[test]
    fn walk_reuses_ancestor_and_nested_projects() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let outer = dunce::canonicalize(temp.path())?;
        let subdir = outer.join("project");
        let nested = subdir.join("nested");
        let file = subdir.join("build").join("a.do");
        fs::create_dir_all(subdir.join("build"))?;
        fs::create_dir_all(&nested)?;
        fs::write(outer.join("stuff.toml"), "exclude = []")?;
        fs::write(nested.join("stuff.toml"), "")?;
        fs::write(&file, "sum x\n")?;
        let root = RootProject {
            strategy: StuffDiscoveryStrategy::Hierarchical,
            project: Project::resolve(
                Configuration::default(),
                &std::env::current_dir()?,
                &NoOpTransformer,
            )?,
        };
        let (files, resolver) =
            project_files_in_path(&[subdir], &root, &NoOpTransformer)?.into_files()?;
        assert_eq!(files.len(), 1);
        assert!(matches!(&files[0], ResolvedFile::Nested(path) if path == &file));
        assert_eq!(
            resolver.projects.into_keys().collect::<Vec<_>>(),
            [outer, nested]
        );
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn verbatim_targets_share_patterns_and_aliases() -> Result<()> {
        for (root, verbatim) in [
            (r"C:\project", r"\\?\C:\project"),
            (r"\\server\share\project", r"\\?\UNC\server\share\project"),
        ] {
            let root = Path::new(root);
            let target = Path::new(verbatim).join(r"vendor\a.do");
            let project = Project::resolve(Configuration::default(), root, &NoOpTransformer)?;
            for pattern in ["vendor", "vendor/*.do"] {
                assert!(project.matches_exclusion(&target, &[FilePattern::new(pattern, root)?]));
            }
            let link = root.join("z.do");
            let file = ResolvedFile::from_candidates(
                target,
                BTreeMap::from([(root.join(r"vendor\a.do"), true), (link.clone(), true)]),
            );
            assert_eq!(file.other_paths().collect::<Vec<_>>(), [link.as_path()]);
        }
        Ok(())
    }

    #[test]
    fn rooted_exclusion() {
        let project = Project {
            settings: Configuration::default()
                .into_settings(Path::new("tmp/vendor"))
                .unwrap(),
            config_path: Some("tmp/other/stuff.toml".into()),
        };
        let patterns = ["tmp", "vendor", "skip.do"].map(FilePattern::Builtin);
        for path in [
            "tmp/vendor/a.do",
            "tmp/other/a.do",
            "tmp/unrelated/vendor/a.do",
        ] {
            assert!(
                !project.matches_exclusion(Path::new(path), &patterns),
                "{path}"
            );
        }
        for path in [
            "tmp/vendor/vendor/a.do",
            "tmp/other/vendor/a.do",
            "tmp/unrelated/skip.do",
        ] {
            assert!(
                project.matches_exclusion(Path::new(path), &patterns),
                "{path}"
            );
        }
    }
}
