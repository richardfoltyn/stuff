use crate::{
    options::{Options, PerFileIgnores},
    settings::{EXCLUDE, FileResolverSettings, FormatterSettings, Settings},
};
use anyhow::Result;
use std::path::{Path, PathBuf};
use stuff_linter::{
    RuleSelector,
    registry::Rule,
    settings::{
        LinterSettings,
        rule_table::RuleTable,
        types::{FilePattern, OutputFormat, PerFileIgnore, UnsafeFixes},
    },
};
use stuff_stata_formatter::{
    StataFormatOptions,
    options::{IndentStyle, IndentWidth, LineWidth, MagicTrailingSemicolon},
};

#[derive(Clone, Debug, Default)]
pub struct RuleSelection {
    pub select: Option<Vec<RuleSelector>>,
    pub ignore: Vec<RuleSelector>,
    pub extend_select: Vec<RuleSelector>,
    pub fixable: Option<Vec<RuleSelector>>,
    pub unfixable: Vec<RuleSelector>,
    pub extend_fixable: Vec<RuleSelector>,
}

#[derive(Clone, Debug, Default)]
pub struct Configuration {
    pub extend: Option<PathBuf>,
    cache_dir: Option<PathBuf>,
    exclude: Option<Vec<FilePattern>>,
    extend_exclude: Vec<FilePattern>,
    force_exclude: Option<bool>,
    respect_gitignore: Option<bool>,
    fix: Option<bool>,
    fix_only: Option<bool>,
    unsafe_fixes: Option<bool>,
    show_fixes: Option<bool>,
    output_format: Option<OutputFormat>,
    line_length: Option<LineWidth>,
    indent_width: Option<IndentWidth>,
    indent_style: Option<IndentStyle>,
    magic_trailing_semicolon: Option<MagicTrailingSemicolon>,
    lint_exclude: Option<Vec<FilePattern>>,
    format_exclude: Option<Vec<FilePattern>>,
    per_file_ignores: Option<Vec<PerFileIgnore>>,
    extend_per_file_ignores: Vec<PerFileIgnore>,
    rule_selections: Vec<RuleSelection>,
}

fn ignores(items: PerFileIgnores, root: &Path) -> Result<Vec<PerFileIgnore>> {
    items
        .into_iter()
        .map(|(pattern, selectors)| {
            let negated = pattern.starts_with('!');
            let pattern = FilePattern::new(pattern.strip_prefix('!').unwrap_or(&pattern), root)?;
            let rules = Rule::ALL
                .iter()
                .copied()
                .filter(|&rule| selectors.iter().any(|s| s.matches(rule)))
                .collect();
            Ok(PerFileIgnore {
                pattern,
                negated,
                rules,
            })
        })
        .collect()
}

impl Configuration {
    /// Resolve file patterns relative to the declaring layer before merging.
    ///
    /// # Errors
    /// Returns an error if a file pattern is invalid.
    pub fn from_options(options: Options, project_root: &Path) -> Result<Self> {
        let patterns = |values: Vec<String>| {
            values
                .iter()
                .map(|s| FilePattern::new(s, project_root))
                .collect::<Result<Vec<_>, _>>()
        };
        let lint = options.lint;
        let selection = RuleSelection {
            select: lint.select,
            ignore: lint.ignore,
            extend_select: lint.extend_select,
            fixable: lint.fixable,
            unfixable: lint.unfixable,
            extend_fixable: lint.extend_fixable,
        };
        Ok(Self {
            extend: options.extend,
            cache_dir: options
                .cache_dir
                .map(|dir| stuff_linter::fs::normalize_path(&project_root.join(dir))),
            exclude: options.exclude.map(patterns).transpose()?,
            extend_exclude: patterns(options.extend_exclude)?,
            force_exclude: options.force_exclude,
            respect_gitignore: options.respect_gitignore,
            fix: options.fix,
            fix_only: options.fix_only,
            unsafe_fixes: options.unsafe_fixes,
            show_fixes: options.show_fixes,
            output_format: options.output_format,
            line_length: options.line_length,
            indent_width: options.indent_width,
            indent_style: options.format.indent_style,
            magic_trailing_semicolon: options.format.skip_magic_trailing_semicolon.map(|skip| {
                if skip {
                    MagicTrailingSemicolon::Ignore
                } else {
                    MagicTrailingSemicolon::Respect
                }
            }),
            lint_exclude: lint.exclude.map(patterns).transpose()?,
            format_exclude: options.format.exclude.map(patterns).transpose()?,
            per_file_ignores: lint
                .per_file_ignores
                .map(|items| ignores(items, project_root))
                .transpose()?,
            extend_per_file_ignores: ignores(lint.extend_per_file_ignores, project_root)?,
            rule_selections: vec![selection],
        })
    }

    /// The left-hand layer has higher priority. Rule updates run base first.
    #[must_use]
    pub fn combine(self, mut base: Self) -> Self {
        base.extend_exclude.extend(self.extend_exclude);
        base.extend_per_file_ignores
            .extend(self.extend_per_file_ignores);
        base.rule_selections.extend(self.rule_selections);
        Self {
            extend: self.extend,
            cache_dir: self.cache_dir.or(base.cache_dir),
            exclude: self.exclude.or(base.exclude),
            force_exclude: self.force_exclude.or(base.force_exclude),
            respect_gitignore: self.respect_gitignore.or(base.respect_gitignore),
            fix: self.fix.or(base.fix),
            fix_only: self.fix_only.or(base.fix_only),
            unsafe_fixes: self.unsafe_fixes.or(base.unsafe_fixes),
            show_fixes: self.show_fixes.or(base.show_fixes),
            output_format: self.output_format.or(base.output_format),
            line_length: self.line_length.or(base.line_length),
            indent_width: self.indent_width.or(base.indent_width),
            indent_style: self.indent_style.or(base.indent_style),
            magic_trailing_semicolon: self
                .magic_trailing_semicolon
                .or(base.magic_trailing_semicolon),
            lint_exclude: self.lint_exclude.or(base.lint_exclude),
            format_exclude: self.format_exclude.or(base.format_exclude),
            per_file_ignores: self.per_file_ignores.or(base.per_file_ignores),
            ..base
        }
    }

    /// # Errors
    /// Returns an error if the combined settings are invalid.
    pub fn into_settings(self, project_root: &Path) -> Result<Settings> {
        let mut exclude = self.exclude.unwrap_or_else(|| EXCLUDE.to_vec());
        exclude.extend(self.extend_exclude);
        let mut per_file_ignores = self.per_file_ignores.unwrap_or_default();
        per_file_ignores.extend(self.extend_per_file_ignores);
        let mut options = StataFormatOptions::default();
        if let Some(width) = self.line_length {
            options = options.with_line_width(width);
        }
        if let Some(width) = self.indent_width {
            options = options.with_indent_width(width);
        }
        if let Some(style) = self.indent_style {
            options = options.with_indent_style(style);
        }
        if let Some(setting) = self.magic_trailing_semicolon {
            options = options.with_magic_trailing_semicolon(setting);
        }
        Ok(Settings {
            cache_dir: self
                .cache_dir
                .unwrap_or_else(|| project_root.join(".stuff_cache")),
            fix: self.fix.unwrap_or_default(),
            fix_only: self.fix_only.unwrap_or_default(),
            unsafe_fixes: match self.unsafe_fixes {
                Some(true) => UnsafeFixes::Enabled,
                Some(false) => UnsafeFixes::Disabled,
                None => UnsafeFixes::Hint,
            },
            show_fixes: self.show_fixes.unwrap_or_default(),
            output_format: self.output_format.unwrap_or_default(),
            file_resolver: FileResolverSettings {
                project_root: project_root.to_owned(),
                exclude,
                force_exclude: self.force_exclude.unwrap_or_default(),
                respect_gitignore: self.respect_gitignore.unwrap_or(true),
            },
            linter: LinterSettings {
                rules: resolve_rules(&self.rule_selections),
                per_file_ignores,
                exclude: self.lint_exclude.unwrap_or_default(),
            },
            formatter: FormatterSettings {
                options,
                exclude: self.format_exclude.unwrap_or_default(),
            },
        })
    }
}

fn resolve_rules(selections: &[RuleSelection]) -> RuleTable {
    let mut table = RuleTable::default();
    for &rule in Rule::ALL {
        let enabled = selected(
            rule,
            selections
                .iter()
                .map(|s| (&s.select, &s.extend_select, &s.ignore)),
        );
        let fixable = selected(
            rule,
            selections
                .iter()
                .map(|s| (&s.fixable, &s.extend_fixable, &s.unfixable)),
        );
        if enabled {
            table.enable(rule, fixable);
        }
    }
    table
}

/// Specificity applies within a layer. An explicit selection resets the
/// previous set. A tie goes to the negative selector.
fn selected<'a>(
    rule: Rule,
    layers: impl Iterator<
        Item = (
            &'a Option<Vec<RuleSelector>>,
            &'a Vec<RuleSelector>,
            &'a Vec<RuleSelector>,
        ),
    >,
) -> bool {
    let mut enabled = true;
    let mut carry = None;
    for (select, extend, ignore) in layers {
        // Carry exclusions to the next layer that changes this selection.
        if select.is_none() && extend.is_empty() && ignore.is_empty() {
            continue;
        }
        let best = |s: &&RuleSelector| s.matches(rule);
        let include = select
            .iter()
            .flatten()
            .chain(extend)
            .filter(best)
            .map(RuleSelector::specificity)
            .max();
        let exclude = ignore
            .iter()
            .filter(best)
            .map(RuleSelector::specificity)
            .max()
            .max(carry.take());
        if select.is_some() || include.is_some() || exclude.is_some() {
            enabled = include > exclude;
        }
        if select.as_ref().is_some_and(Vec::is_empty) && extend.is_empty() {
            carry = ignore
                .iter()
                .filter(best)
                .map(RuleSelector::specificity)
                .max();
        }
    }
    enabled
}
