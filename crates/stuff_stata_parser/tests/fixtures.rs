use ruff_source_file::{LineIndex, OneIndexed};
use ruff_text_size::{Ranged, TextLen, TextRange, TextSize};
use std::fmt::Write;
use stuff_stata_ast::{Delimiter, ModModule, ProtectedKind, Stmt, token::TokenKind};
use stuff_stata_index::Indexer;
use stuff_stata_parser::{ParseOptions, Parsed, parse_module, parse_unchecked};
mod ssc;

mod validation;
use validation::{Nodes, reconstruct};

fn validate_module<'a>(source: &'a str, module: &'a ModModule) -> Nodes<'a> {
    let nodes = validation::validate_module(source, module);
    for range in &nodes.opaque {
        assert!(!range.is_empty() && range.len() < source.text_len());
    }
    nodes
}

fn validate<'a>(source: &'a str, parsed: &'a Parsed<ModModule>) -> Nodes<'a> {
    reconstruct(source, parsed);
    validate_module(source, parsed.syntax())
}

#[test]
fn valid_syntax() {
    let source = include_str!("../resources/valid/boundaries.do");
    let parsed = parse_module(source).unwrap();
    validate(source, &parsed);
    let index = Indexer::from_tokens(parsed.tokens(), source);
    let statements: Vec<_> = index
        .statement_ranges()
        .iter()
        .map(|r| &source[*r])
        .collect();
    assert_eq!(
        statements,
        [
            "#del ;",
            "quietly summarize x",
            "sum y ///\n if y > 0",
            "#deli cr",
            "foreach item in $ITEMS {",
            "di \"`item'\"",
            "}",
            "forvalues i = 1/$LIMIT {",
            "local value = `i'^2",
            "}",
            "local text `\"a `\"b; /* */\"' c\"'",
            "local refs `no`opt''``opt''${NAME}$NAME",
            "count",
            "python:",
            "end",
            "mata: f()"
        ]
    );
    assert_eq!(index.comment_ranges().len(), 4);
    assert_eq!(index.continuation_ranges().len(), 1);
    let macros: Vec<_> = parsed
        .tokens()
        .iter()
        .filter(|t| t.kind().is_macro())
        .map(|t| &source[t.range()])
        .collect();
    assert_eq!(
        macros,
        [
            "$ITEMS",
            "$LIMIT",
            "`i'",
            "`no`opt''",
            "``opt''",
            "${NAME}",
            "$NAME"
        ]
    );
}

#[test]
fn plots_and_matrix_expressions() {
    let source = include_str!("../resources/valid/plots.do");
    let parsed = parse_module(source).unwrap();
    validate(source, &parsed);
    let [
        Stmt::Command(plot),
        Stmt::Command(raw),
        Stmt::Command(matrix),
        Stmt::Command(literal),
    ] = parsed.suite().as_slice()
    else {
        panic!()
    };
    let [scatter, function] = plot.plots.as_slice() else {
        panic!()
    };
    assert_eq!(&source[scatter.range], "(scatter y x, msize(small))");
    assert_eq!(&source[scatter.options[0].range], "msize(small)");
    assert_eq!(&source[function.name], "function");
    assert_eq!(
        &source[function.expression.as_ref().unwrap().range()],
        "x+1"
    );
    assert_eq!(&source[plot.options[0].range], "legend(off)");
    assert_eq!(raw.opaque, [raw.range]);
    assert_eq!(
        &source[matrix.assignment.as_ref().unwrap().range()],
        "B[1,2]+I(2)"
    );
    assert!(literal.assignment.is_none());
}

#[test]
fn invalid_syntax() {
    let source = include_str!("../resources/invalid/recovery.do");
    let parsed = parse_unchecked(source, ParseOptions::default());
    reconstruct(source, &parsed);
    let mut actual = String::new();
    let lines = LineIndex::from_source_text(source);
    for error in parsed.errors() {
        let location = lines.line_column(error.start(), source);
        writeln!(
            actual,
            "{}:{} {}",
            location.line, location.column, error.error
        )
        .unwrap();
    }
    assert_eq!(actual, include_str!("snapshots/recovery.snap"));
    assert_eq!(parse_module(source).unwrap_err(), parsed.errors()[0]);
    let stuff_stata_ast::Mod::Module(module) = parsed.syntax();
    assert_eq!(
        &source[module.body.last().unwrap().range()],
        "summarize good"
    );
}
