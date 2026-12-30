//! Offline oracles shared by Proptest and the standalone libFuzzer targets.
use ruff_text_size::{Ranged, TextRange};
use std::{path::Path, sync::LazyLock};
use stuff_linter::{
    linter::{lint_fix, lint_only},
    settings::{LinterSettings, flags::Noqa, types::UnsafeFixes},
};
use stuff_stata_ast::{
    Expr, Mod, Stmt,
    comparable::ComparableExpr,
    token::{TokenKind as K, Tokens},
    visitor::Visitor,
};
use stuff_stata_formatter::{
    FormatModuleError, StataFormatOptions, format_module_source,
    options::{IndentStyle, IndentWidth, LineWidth},
};
use stuff_stata_parser::{ParseOptions, Parsed, parse_module, parse_unchecked};

#[path = "../../../stuff_stata_parser/tests/validation/mod.rs"]
mod validation;

static SETTINGS: LazyLock<LinterSettings> = LazyLock::new(LinterSettings::default);

// Both narrow profiles leave 24 columns for a command one level inside a block.
pub static FORMAT_OPTIONS: LazyLock<[StataFormatOptions; 3]> = LazyLock::new(|| {
    [
        StataFormatOptions::default(),
        StataFormatOptions::default()
            .with_indent_style(IndentStyle::Tab)
            .with_line_width(LineWidth::try_from(28).unwrap()),
        StataFormatOptions::default()
            .with_indent_width(IndentWidth::try_from(2).unwrap())
            .with_line_width(LineWidth::try_from(26).unwrap()),
    ]
});

fn parse(source: &str) -> Parsed<Mod> {
    parse_unchecked(source, ParseOptions::default())
}

/// # Panics
/// If the token stream loses bytes, ranges are invalid or recovery is unstable.
pub fn parse_simple(source: &str) {
    let parsed = parse(source);
    validation::reconstruct(source, &parsed);
    let Mod::Module(module) = parsed.syntax();
    validation::validate_module(source, module);
    assert_eq!(parsed, parse(source));
    match parse_module(source) {
        Ok(checked) => {
            assert!(parsed.has_valid_syntax());
            assert_eq!(checked.syntax(), module);
            assert_eq!(checked.tokens(), parsed.tokens());
        }
        Err(error) => assert_eq!(parsed.errors().first(), Some(&error)),
    }
}

#[derive(Default)]
struct Expressions<'a>(Vec<&'a Expr>);
impl<'a> Visitor<'a> for Expressions<'a> {
    fn visit_expr(&mut self, expr: &'a Expr) {
        self.0.push(expr);
    }
}

fn varlist<'a>(tokens: &Tokens, source: &'a str, range: Option<TextRange>) -> Vec<(&'a str, bool)> {
    let mut previous = None;
    tokens
        .in_range(range.unwrap_or_default())
        .iter()
        .filter(|t| !t.kind().is_trivia())
        .map(|t| {
            let joined = previous == Some(t.start());
            previous = Some(t.end());
            (&source[t.range()], joined)
        })
        .collect()
}

// Compare shape independently of offsets and command spelling. Pair preorder
// with body lengths so moving a statement out of a block cannot go unnoticed.
fn equivalent(source: &str, output: &str) {
    let before = parse_module(source).unwrap();
    let after = parse_module(output).unwrap();
    validation::reconstruct(output, &after);
    let a = validation::validate_module(source, before.syntax());
    let b = validation::validate_module(output, after.syntax());
    assert_eq!(a.statements.len(), b.statements.len());
    for (x, y) in a.statements.into_iter().zip(b.statements) {
        assert_eq!(x.prefixes().len(), y.prefixes().len());
        match (x, y) {
            (Stmt::Block(x), Stmt::Block(y)) => {
                assert_eq!((x.kind, x.body.len()), (y.kind, y.body.len()));
            }
            (Stmt::Program(x), Stmt::Program(y)) => assert_eq!(
                (&source[x.name], x.body.len(), x.end.is_some()),
                (&output[y.name], y.body.len(), y.end.is_some())
            ),
            (Stmt::Directive(x), Stmt::Directive(y)) => assert_eq!(x.delimiter, y.delimiter),
            (Stmt::Protected(x), Stmt::Protected(y)) => {
                assert_eq!((x.kind, x.ambiguous), (y.kind, y.ambiguous));
                assert_eq!(&source[x.unprefixed_range()], &output[y.unprefixed_range()]);
            }
            (Stmt::Macro(x), Stmt::Macro(y)) => {
                assert_eq!((x.kind, &source[x.name]), (y.kind, &output[y.name]));
                if x.expression.is_none() {
                    assert_eq!(
                        &source[x.keyword.end().to_usize()..x.end().to_usize()],
                        &output[y.keyword.end().to_usize()..y.end().to_usize()]
                    );
                }
            }
            (Stmt::Command(x), Stmt::Command(y)) => {
                assert_eq!(
                    (x.options.len(), x.weights.len(), x.plots.len()),
                    (y.options.len(), y.weights.len(), y.plots.len())
                );
                assert_eq!(
                    varlist(before.tokens(), source, x.varlist),
                    varlist(after.tokens(), output, y.varlist)
                );
            }
            (Stmt::If(_), Stmt::If(_)) => {}
            _ => panic!("changed statement: {x:?} -> {y:?}"),
        }
    }
    assert!(
        a.opaque
            .iter()
            .map(|&r| &source[r])
            .eq(b.opaque.iter().map(|&r| &output[r])),
        "changed opaque bytes"
    );
    let mut left = Expressions::default();
    let mut right = Expressions::default();
    left.visit_body(before.suite());
    right.visit_body(after.suite());
    assert!(
        left.0
            .into_iter()
            .map(|e| ComparableExpr(e, source))
            .eq(right.0.into_iter().map(|e| ComparableExpr(e, output))),
        "changed expression"
    );
}

#[derive(Debug, PartialEq, Eq)]
struct LayoutToken<'a> {
    kind: K,
    text: &'a str,
    joined: bool,
    findings: Vec<(&'static str, bool)>,
}

// Anchor lint findings to token ordinals. Equal totals alone could mask a
// suppression moving between two occurrences of the same abbreviation.
fn layout(source: &str) -> Vec<LayoutToken<'_>> {
    let parsed = parse(source);
    let lint = lint_only(Path::new("input.do"), &SETTINGS, Noqa::Enabled, source);
    assert!(!lint.has_invalid_syntax());
    let mut findings = lint.diagnostics.iter().peekable();
    let mut previous = None;
    let mut result = Vec::new();
    for token in parsed.tokens() {
        let kind = token.kind();
        if kind == K::Newline {
            previous = None;
        }
        if kind == K::Newline || kind.is_trivia() && kind != K::StarComment {
            continue;
        }
        let joined = previous.is_some_and(|(end, was_macro)| {
            (was_macro || kind.is_macro()) && !kind.is_boundary() && end == token.start()
        });
        previous = (!kind.is_boundary()).then_some((token.end(), kind.is_macro()));
        let mut here = Vec::new();
        while let Some(d) = findings.next_if(|d| d.start() < token.end()) {
            assert!(token.range().contains_range(d.range()));
            here.push((
                d.code(),
                d.fix
                    .as_ref()
                    .is_some_and(|fix| fix.applies(UnsafeFixes::Hint.required_applicability())),
            ));
        }
        result.push(LayoutToken {
            kind,
            text: &source[token.range()],
            joined,
            findings: here,
        });
    }
    assert!(findings.next().is_none());
    result
}

/// Return the formatted text or the original input on a syntax error.
///
/// # Panics
/// If formatting changes structure, diagnostics or the second pass.
#[must_use]
pub fn formatter_validity(source: &str, options: &StataFormatOptions) -> String {
    let format = |code: &str| format_module_source(code, options.clone());
    if let Err(error) = parse_module(source) {
        assert_eq!(
            format(source).unwrap_err(),
            FormatModuleError::ParseError(error)
        );
        return source.to_owned();
    }
    let printed = format(source).unwrap();
    let output = printed.as_code();
    equivalent(source, output);
    assert_eq!(layout(source), layout(output));
    assert_eq!(format(output).unwrap().as_code(), output);
    output.to_owned()
}

/// Return the result of applying default safe fixes.
///
/// # Panics
/// If edits disagree with the diagnostics, change structure or fail to converge.
#[must_use]
pub fn fix_validity(source: &str) -> String {
    let path = Path::new("input.do");
    let lint = lint_only(path, &SETTINGS, Noqa::Enabled, source);
    let invalid = parse(source).has_syntax_errors();
    assert_eq!(lint.has_invalid_syntax(), invalid);
    let policy = UnsafeFixes::Hint;
    let fixed = lint_fix(path, Noqa::Enabled, policy, &SETTINGS, source).unwrap();
    assert_eq!(fixed.result.has_invalid_syntax(), invalid);
    // Replay the advertised safe replacements backwards on the original
    // buffer. All four rules have disjoint, single-range edits.
    let mut expected = source.to_owned();
    let mut count = 0;
    for diagnostic in lint.diagnostics.iter().rev() {
        let _ = &source[diagnostic.range()];
        if let Some(fix) = &diagnostic.fix {
            assert!(!invalid);
            let [edit] = fix.edits() else {
                panic!("expected one replacement")
            };
            assert_eq!(edit.range(), diagnostic.range());
            if fix.applies(policy.required_applicability()) {
                expected.replace_range(edit.range().to_std_range(), edit.content().unwrap());
                count += 1;
            }
        }
    }
    assert_eq!(fixed.transformed, expected);
    assert_eq!(fixed.fixed.values().sum::<usize>(), count);
    if invalid {
        let unsafe_result =
            lint_fix(path, Noqa::Enabled, UnsafeFixes::Enabled, &SETTINGS, source).unwrap();
        assert_eq!(unsafe_result.transformed, source);
        assert!(unsafe_result.fixed.is_empty());
    } else {
        equivalent(source, &expected);
        let again = lint_fix(path, Noqa::Enabled, policy, &SETTINGS, &expected).unwrap();
        assert!(again.fixed.is_empty());
        assert_eq!(again.transformed, expected);
    }
    expected
}

/// # Panics
/// If either workflow fails its individual checks or the final buffers differ.
pub fn combined(source: &str) {
    let fixed = fix_validity(source);
    for options in FORMAT_OPTIONS.iter() {
        let formatted = formatter_validity(source, options);
        let fix_first = formatter_validity(&fixed, options);
        let format_first = fix_validity(&formatted);
        // Expanding a name may push a line over the width limit.
        assert_eq!(
            formatter_validity(&format_first, options),
            fix_first,
            "{options:?}"
        );
        assert_eq!(fix_validity(&fix_first), fix_first, "{options:?}");
    }
}
