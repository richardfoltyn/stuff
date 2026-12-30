use crate::{
    fs::{normalize_path, path_for_match},
    registry::RuleSet,
};
use globset::{Glob, GlobMatcher};
use ruff_diagnostics::Applicability;
use std::path::Path;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum UnsafeFixes {
    Enabled,
    #[default]
    Hint,
    Disabled,
}

impl UnsafeFixes {
    #[must_use]
    pub fn required_applicability(self) -> Applicability {
        if self == Self::Enabled {
            Applicability::Unsafe
        } else {
            Applicability::Safe
        }
    }
}

/// A separator-free glob matches basenames at any depth.
#[derive(Debug, Clone)]
pub enum FilePattern {
    /// Default exclusions are exact basenames, independent of the project root.
    Builtin(&'static str),
    User {
        matcher: GlobMatcher,
        basename: bool,
    },
}

impl FilePattern {
    /// # Errors
    /// Returns an error for an invalid glob.
    pub fn new(pattern: &str, root: &Path) -> Result<Self, globset::Error> {
        let basename = !pattern.contains(std::path::is_separator);
        let glob = if basename {
            Glob::new(pattern)?
        } else {
            // Treat the configuration directory as a literal, even if its name
            // contains glob metacharacters. Only the user's pattern is a glob.
            let root = globset::escape(&path_for_match(root).to_string_lossy());
            let path = normalize_path(&Path::new(&root).join(pattern));
            Glob::new(&path.to_string_lossy())?
        };
        Ok(Self::User {
            matcher: glob.compile_matcher(),
            basename,
        })
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Builtin(name) => name,
            Self::User { matcher, .. } => matcher.glob().glob(),
        }
    }

    #[must_use]
    pub fn is_match(&self, path: &Path) -> bool {
        match self {
            Self::Builtin(pattern) => path.file_name().is_some_and(|name| name == *pattern),
            Self::User {
                matcher,
                basename: true,
            } => path.file_name().is_some_and(|name| matcher.is_match(name)),
            Self::User {
                matcher,
                basename: false,
            } => matcher.is_match(path_for_match(path)),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PerFileIgnore {
    pub pattern: FilePattern,
    pub negated: bool,
    pub rules: RuleSet,
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Deserialize, Debug, Default)]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
#[serde(rename_all = "kebab-case")]
pub enum OutputFormat {
    Concise,
    #[default]
    Full,
    Json,
    JsonLines,
}

impl OutputFormat {
    #[must_use]
    pub const fn is_human_readable(self) -> bool {
        matches!(self, Self::Full | Self::Concise)
    }
}
