use std::path::{Path, PathBuf};
use stuff_linter::settings::{
    LinterSettings,
    types::{FilePattern, OutputFormat, UnsafeFixes},
};
use stuff_stata_formatter::StataFormatOptions;

pub(crate) static EXCLUDE: &[FilePattern] = &[
    FilePattern::Builtin(".git"),
    FilePattern::Builtin(".hg"),
    FilePattern::Builtin(".svn"),
    FilePattern::Builtin(".venv"),
    FilePattern::Builtin(".stuff_cache"),
    FilePattern::Builtin("node_modules"),
    FilePattern::Builtin("target"),
    FilePattern::Builtin("venv"),
    FilePattern::Builtin("build"),
    FilePattern::Builtin("dist"),
];

#[derive(Debug, Clone)]
pub struct Settings {
    pub cache_dir: PathBuf,
    pub fix: bool,
    pub fix_only: bool,
    pub unsafe_fixes: UnsafeFixes,
    pub output_format: OutputFormat,
    pub show_fixes: bool,
    pub file_resolver: FileResolverSettings,
    pub linter: LinterSettings,
    pub formatter: FormatterSettings,
}

#[derive(Debug, Clone)]
pub struct FileResolverSettings {
    pub project_root: PathBuf,
    pub exclude: Vec<FilePattern>,
    pub respect_gitignore: bool,
    pub force_exclude: bool,
}

impl FileResolverSettings {
    #[must_use]
    pub fn is_excluded(&self, path: &Path) -> bool {
        self.exclude.iter().any(|pattern| pattern.is_match(path))
    }
}

#[derive(Debug, Clone, Default)]
pub struct FormatterSettings {
    pub exclude: Vec<FilePattern>,
    pub options: StataFormatOptions,
}

impl std::fmt::Display for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        use stuff_linter::registry::Rule;
        use stuff_stata_formatter::options::FormatOptions;
        let resolver = &self.file_resolver;
        let format = &self.formatter.options;
        let patterns = |items: &[FilePattern]| {
            items
                .iter()
                .map(FilePattern::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        };
        writeln!(f, "cache_dir = {}", self.cache_dir.display())?;
        writeln!(f, "project_root = {}", resolver.project_root.display())?;
        writeln!(f, "exclude = [{}]", patterns(&resolver.exclude))?;
        writeln!(f, "force_exclude = {}", resolver.force_exclude)?;
        writeln!(f, "respect_gitignore = {}", resolver.respect_gitignore)?;
        writeln!(f, "fix = {}", self.fix)?;
        writeln!(f, "fix_only = {}", self.fix_only)?;
        writeln!(f, "unsafe_fixes = {:?}", self.unsafe_fixes)?;
        writeln!(f, "output_format = {:?}", self.output_format)?;
        writeln!(f, "show_fixes = {}", self.show_fixes)?;
        writeln!(f, "linter.exclude = [{}]", patterns(&self.linter.exclude))?;
        for &rule in Rule::ALL {
            if self.linter.rules.enabled(rule) {
                writeln!(
                    f,
                    "linter.rules.{} = {} (fixable = {})",
                    rule.noqa_code(),
                    rule.name(),
                    self.linter.rules.should_fix(rule)
                )?;
            }
        }
        for item in &self.linter.per_file_ignores {
            let prefix = if item.negated { "!" } else { "" };
            let codes: Vec<_> = item.rules.iter().map(|r| r.noqa_code()).collect();
            writeln!(
                f,
                "linter.per_file_ignores.{prefix}{} = {}",
                item.pattern.as_str(),
                codes.join(", ")
            )?;
        }
        writeln!(
            f,
            "formatter.exclude = [{}]",
            patterns(&self.formatter.exclude)
        )?;
        writeln!(f, "formatter.indent_style = {}", format.indent_style())?;
        writeln!(f, "formatter.indent_width = {}", format.indent_width())?;
        writeln!(f, "formatter.line_width = {}", format.line_width())?;
        writeln!(
            f,
            "formatter.magic_trailing_semicolon = {}",
            format.magic_trailing_semicolon()
        )
    }
}
