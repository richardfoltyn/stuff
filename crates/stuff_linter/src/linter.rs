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
    if parsed.has_syntax_errors() {
        return parsed
            .errors()
            .iter()
            .map(|error| Diagnostic::invalid_syntax(error.range(), error.error.to_string()))
            .collect();
    }
    let Mod::Module(module) = parsed.syntax();
    let mut context = LintContext::new(path, source, settings, parsed.tokens());
    crate::checkers::tokens::check_tokens(parsed.tokens(), &mut context);
    check_ast(module, parsed.tokens(), &mut context);
    let mut diagnostics = context.diagnostics;
    diagnostics.retain_mut(|diagnostic| {
        let Some(rule) = diagnostic.rule else {
            return true;
        };
        if !settings.rules.should_fix(rule) {
            diagnostic.fix = None;
        }
        noqa == Noqa::Disabled || !rule_is_ignored(rule, diagnostic.start(), source, indexer)
    });
    diagnostics.sort_by_key(|diagnostic| (diagnostic.start(), diagnostic.rule));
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
