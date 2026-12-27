use crate::{
    checkers::ast::{LintContext, check_ast},
    fix::{fix_file, validate::equivalent},
    message::Diagnostic,
    noqa::rule_is_ignored,
    registry::Rule,
    settings::{LinterSettings, flags::Noqa, types::UnsafeFixes},
};
use anyhow::{Result, ensure};
use ruff_text_size::Ranged;
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
};
use stuff_stata_ast::Mod;
use stuff_stata_index::Indexer;
use stuff_stata_parser::{ParseOptions, Parsed, parse_unchecked};

use ruff_source_file::LineIndex;
use stuff_stata_ast::token::TokenKind;

const MAX_ITERATIONS: usize = 100;
pub type FixTable = BTreeMap<Rule, usize>;

#[derive(Debug)]
pub struct LinterResult {
    pub diagnostics: Vec<Diagnostic>,
    has_valid_syntax: bool,
}

impl LinterResult {
    #[must_use]
    pub fn has_invalid_syntax(&self) -> bool {
        !self.has_valid_syntax
    }
}

#[derive(Debug)]
pub struct FixerResult<'a> {
    pub result: LinterResult,
    pub transformed: Cow<'a, str>,
    pub fixed: FixTable,
}

#[must_use]
pub fn check_path(
    path: &Path,
    source: &str,
    indexer: &Indexer,
    settings: &LinterSettings,
    noqa: Noqa,
    parsed: &Parsed<Mod>,
) -> Vec<Diagnostic> {
    let mut context = LintContext::new(path, source, settings);
    crate::checkers::tokens::check_tokens(parsed.tokens(), &mut context);
    if parsed.has_valid_syntax() {
        let Mod::Module(module) = parsed.syntax();
        check_ast(module, parsed.tokens(), &mut context);
    } else {
        context.diagnostics.extend(
            parsed
                .errors()
                .iter()
                .map(|error| Diagnostic::invalid_syntax(error.range(), error.error.to_string())),
        );
    }
    let mut diagnostics = context.diagnostics;
    diagnostics.retain_mut(|diagnostic| {
        let Some(rule) = diagnostic.rule() else {
            return true;
        };
        if parsed.has_syntax_errors() || !settings.rules.should_fix(rule) {
            diagnostic.fix = None;
        }
        noqa == Noqa::Disabled || !rule_is_ignored(rule, diagnostic.start(), source, indexer)
    });
    diagnostics.sort_by_key(|diagnostic| (diagnostic.start(), diagnostic.rule()));
    diagnostics
}

#[must_use]
pub fn lint_only(path: &Path, settings: &LinterSettings, noqa: Noqa, source: &str) -> LinterResult {
    let parsed = parse_unchecked(source, ParseOptions::default());
    lint_parsed(path, settings, noqa, source, &parsed)
}

fn lint_parsed(
    path: &Path,
    settings: &LinterSettings,
    noqa: Noqa,
    source: &str,
    parsed: &Parsed<Mod>,
) -> LinterResult {
    let indexer = Indexer::from_tokens(parsed.tokens(), source);
    let diagnostics = check_path(path, source, &indexer, settings, noqa, parsed);
    LinterResult {
        diagnostics,
        has_valid_syntax: parsed.has_valid_syntax(),
    }
}

pub struct SuppressionResult {
    pub transformed: String,
    pub count: usize,
    pub skipped: Vec<usize>,
}

/// Return validated physical-line directives for the selected findings.
/// The caller owns the intervening-edit check and file replacement.
///
/// # Errors
/// Returns an error if the input is invalid, an edit changes executable
/// tokens or the remaining diagnostics differ from the skipped lines.
pub fn add_suppressions_to_path(
    path: &Path,
    source: &str,
    settings: &LinterSettings,
    reason: &str,
) -> Result<SuppressionResult> {
    ensure!(
        !reason.contains(['\n', '\r']),
        "Invalid multiline suppression reason"
    );
    let parsed = parse_unchecked(source, ParseOptions::default());
    ensure!(
        parsed.has_valid_syntax(),
        "Cannot add directives to invalid syntax"
    );
    let findings = lint_parsed(path, settings, Noqa::Enabled, source, &parsed).diagnostics;
    let index = LineIndex::from_source_text(source);
    let (transformed, added, skipped) =
        crate::noqa::add_suppression(source, parsed.tokens(), &findings, reason, &index);
    if !added.is_empty() {
        let after = parse_unchecked(&transformed, ParseOptions::default());
        let next = LineIndex::from_source_text(&transformed);
        ensure!(
            after.has_valid_syntax()
                && index.line_count() == next.line_count()
                && executable(&parsed, source).eq(executable(&after, &transformed)),
            "A suppression would change Stata syntax"
        );
        let remaining =
            lint_parsed(path, settings, Noqa::Enabled, &transformed, &after).diagnostics;
        let expected = findings
            .iter()
            .map(|d| (index.line_column(d.start(), source), d.rule()))
            .filter(|(at, _)| !added.contains(&at.line));
        let actual = remaining
            .iter()
            .map(|d| (next.line_column(d.start(), &transformed), d.rule()));
        ensure!(
            expected.eq(actual),
            "A suppression would change unrelated diagnostics"
        );
    }
    Ok(SuppressionResult {
        transformed,
        count: added.len(),
        skipped,
    })
}

fn executable<'a>(
    parsed: &'a Parsed<Mod>,
    source: &'a str,
) -> impl Iterator<Item = (TokenKind, &'a str)> {
    parsed
        .tokens()
        .iter()
        .filter_map(|token| match token.kind() {
            TokenKind::Whitespace | TokenKind::Comment => None,
            TokenKind::StarComment => Some((TokenKind::StarComment, "*")),
            kind => Some((kind, &source[token.range()])),
        })
}

/// Recheck every changed buffer before returning it to the caller.
///
/// # Errors
/// Returns an error on invalid edits, newly invalid syntax or lack of convergence.
pub fn lint_fix<'a>(
    path: &Path,
    noqa: Noqa,
    unsafe_fixes: UnsafeFixes,
    settings: &LinterSettings,
    source: &'a str,
) -> Result<FixerResult<'a>> {
    let mut transformed = Cow::Borrowed(source);
    let mut fixed = FixTable::new();
    let mut seen = HashSet::new();
    let mut parsed = parse_unchecked(source, ParseOptions::default());
    loop {
        let result = lint_parsed(path, settings, noqa, &transformed, &parsed);
        let Some(applied) = fix_file(&result.diagnostics, &transformed, unsafe_fixes)? else {
            return Ok(FixerResult {
                result,
                transformed,
                fixed,
            });
        };
        ensure!(seen.len() < MAX_ITERATIONS, "Too many fix iterations");
        let mut hasher = DefaultHasher::new();
        transformed.hash(&mut hasher);
        ensure!(
            seen.insert(hasher.finish()),
            "Cycle detected while applying fixes"
        );
        let reparsed = parse_unchecked(&applied.code, ParseOptions::default());
        ensure!(reparsed.has_valid_syntax(), "Fix introduced a syntax error");
        ensure!(
            equivalent(&parsed, &transformed, &reparsed, &applied.code),
            "Fix changed the parsed operation"
        );
        parsed = reparsed;
        for (rule, count) in applied.fixes {
            *fixed.entry(rule).or_default() += count;
        }
        transformed = Cow::Owned(applied.code);
    }
}
