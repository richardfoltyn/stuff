use super::CliTest;
use ruff_text_size::{Ranged, TextRange};
use std::{fs, path::Path};
use stuff_stata_ast::{
    Expr, Stmt, Weight,
    token::TokenKind,
    visitor::{self, Visitor},
};
use stuff_stata_parser::parse_module;

#[derive(Default)]
struct Spans {
    protected: Vec<TextRange>,
    names: Vec<TextRange>,
}

impl<'a> Visitor<'a> for Spans {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Command(command) => self.protected.extend(&command.opaque),
            Stmt::Protected(node) => self.protected.push(node.range),
            _ => {}
        }
        visitor::walk_stmt(self, stmt);
    }
    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Opaque(node) = expr {
            self.protected.push(node.range);
        }
        visitor::walk_expr(self, expr);
    }
    fn visit_weight(&mut self, weight: &'a Weight) {
        self.names.extend(&weight.names);
        if let Some(expr) = &weight.expression {
            self.visit_expr(expr);
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Structure<'a> {
    tokens: Vec<(TokenKind, &'a str)>,
    protected: Vec<&'a str>,
}

// Ignore only line-leading indentation. Resolve names only in parsed weight positions.
fn structure(source: &str) -> Structure<'_> {
    let parsed = parse_module(source).unwrap();
    let mut spans = Spans::default();
    spans.visit_body(parsed.suite());
    let mut tokens = Vec::new();
    for token in parsed.tokens() {
        let start = token.start().to_usize();
        if token.kind() == TokenKind::Whitespace
            && (start == 0 || source[..start].ends_with(['\r', '\n', '\u{feff}']))
        {
            continue;
        }
        let mut text = &source[token.range()];
        if spans.names.contains(&token.range()) {
            text = Weight::canonical_name(text).unwrap_or(text);
        }
        tokens.push((token.kind(), text));
    }
    Structure {
        tokens,
        protected: spans
            .protected
            .iter()
            .map(|&range| &source[range])
            .collect(),
    }
}

#[test]
fn combined_workflow() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ssc");
    let test = CliTest::new();
    let mut originals = Vec::new();
    for package in fs::read_dir(root).unwrap() {
        let directory = package.unwrap().path();
        if !directory.is_dir() {
            continue;
        }
        for file in fs::read_dir(directory).unwrap() {
            let path = file.unwrap().path();
            if !matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some("do" | "ado")
            ) {
                continue;
            }
            let name = path.file_name().unwrap().to_str().unwrap();
            let source = fs::read_to_string(&path).unwrap();
            test.write(name, &source);
            originals.push((test.0.join(name), source));
        }
    }
    assert_eq!(originals.len(), 10);
    let output = test.run(&["check", "--output-format", "json"], b"", 1);
    let diagnostics: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        diagnostics
            .iter()
            .all(|d| d["code"] == "ABR003" && d["fix"]["applicability"] == "safe")
    );
    assert_eq!(diagnostics.len(), 36);
    test.run(&["check", "--fix"], b"", 0);
    for (path, source) in &originals {
        let fixed = fs::read_to_string(path).unwrap();
        assert!(
            structure(source) == structure(&fixed),
            "unexpected lint edit in {}",
            path.display()
        );
    }
    test.run(&["format", "--exit-non-zero-on-format"], b"", 1);
    for (path, source) in &originals {
        let formatted = fs::read_to_string(path).unwrap();
        if path.ends_with("apc_ie.ado") {
            assert_eq!(formatted.lines().nth(1), Some("*! v1.2 24July2006 SSW"));
        }
        assert!(
            structure(source) == structure(&formatted),
            "unexpected formatting edit in {}",
            path.display()
        );
    }
    for cmd in ["check", "format"] {
        let second = test.run(&[cmd, "--diff"], b"", 0);
        assert_eq!(second.stdout, b"");
    }
    test.run(&["check", "--fix", "--exit-non-zero-on-fix"], b"", 0);
    test.run(&["format", "--exit-non-zero-on-format"], b"", 0);
}
