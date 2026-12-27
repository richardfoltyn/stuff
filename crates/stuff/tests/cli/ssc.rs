use super::CliTest;
use ruff_text_size::{Ranged, TextRange};
use std::{borrow::Cow, fs, path::Path};
use stuff_stata_ast::{
    Expr, OptionArgument, Prefix, Stmt, Weight,
    token::TokenKind,
    visitor::{self, Visitor},
};
use stuff_stata_parser::parse_module;

#[derive(Default)]
struct Spans {
    protected: Vec<TextRange>,
    names: std::collections::HashSet<TextRange>,
}

impl<'a> Visitor<'a> for Spans {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Command(command) => {
                self.protected.extend(&command.opaque);
                self.names.insert(command.name);
                self.names.extend(command.subcommand);
            }
            Stmt::Program(program) => {
                self.names.insert(program.keyword);
                self.names.extend(program.define);
            }
            Stmt::Macro(definition) => {
                self.names.insert(definition.keyword);
            }
            Stmt::Block(block) => {
                self.names.insert(block.keyword);
            }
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
    fn visit_prefix(&mut self, prefix: &'a Prefix) {
        self.names.insert(prefix.name);
    }
    fn visit_option(&mut self, option: &'a OptionArgument) {
        self.names.insert(option.name);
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
    tokens: Vec<(TokenKind, Cow<'a, str>)>,
    protected: Vec<&'a str>,
    macro_edges: Vec<(bool, bool)>,
}

// Independently pin every spelling change seen in the ten-file corpus.
fn expanded(text: &str) -> &str {
    match text {
        "mat" => "matrix",
        "di" | "dis" => "display",
        "loc" => "local",
        "capt" | "cap" => "capture",
        "forv" | "forval" => "forvalues",
        "prog" => "program",
        "qui" => "quietly",
        "gen" => "generate",
        "eret" => "ereturn",
        "tab" => "tabulate",
        "noi" => "noisily",
        "su" | "sum" => "summarize",
        "est" => "estimates",
        "sto" => "store",
        "la" | "lab" => "label",
        "ret" => "return",
        "var" => "variable",
        "def" => "define",
        "val" => "values",
        "ren" => "rename",
        "mean" => "meanonly",
        "sep" => "separator",
        _ => Weight::canonical_name(text).unwrap_or(text),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    Fix,
    Format,
}

fn structure(source: &str, pass: Pass) -> Structure<'_> {
    let parsed = parse_module(source).unwrap();
    let mut spans = Spans::default();
    spans.visit_body(parsed.suite());
    let mut tokens = Vec::new();
    let mut newline_mode = true;
    let mut statement = false;
    let mut macro_edges = Vec::new();
    for (i, token) in parsed.tokens().iter().enumerate() {
        let start = token.start().to_usize();
        if token.kind() == TokenKind::Whitespace
            && (start == 0 || source[..start].ends_with(['\r', '\n', '\u{feff}']))
        {
            continue;
        }
        let mut text = &source[token.range()];
        if pass == Pass::Format {
            match token.kind() {
                TokenKind::Whitespace | TokenKind::NonLogicalNewline => continue,
                TokenKind::Continuation if text.trim_end() == "///" => continue,
                TokenKind::Newline => {
                    if !statement {
                        continue;
                    }
                    statement = false;
                }
                TokenKind::Comment => text = text[2..].trim_matches([' ', '\t']),
                TokenKind::Semicolon => statement = false,
                kind if !kind.is_trivia() => statement = true,
                _ => {}
            }
            if token.kind().is_macro() {
                let adjacent = |pos: usize| {
                    parsed
                        .tokens()
                        .get(pos)
                        .is_some_and(|t| !t.kind().is_trivia() && !t.kind().is_boundary())
                };
                macro_edges.push((i > 0 && adjacent(i - 1), adjacent(i + 1)));
            }
            tokens.push((token.kind(), Cow::Borrowed(text)));
            continue;
        }
        if token.kind() == TokenKind::Directive {
            newline_mode = text.ends_with("cr");
        }
        if token.kind() == TokenKind::StarComment
            && newline_mode
            && !text.starts_with("*!")
            && !text.contains(['\n', '\r'])
        {
            let body = &text[1..];
            let space = if body.is_empty() || body.starts_with(char::is_whitespace) {
                ""
            } else {
                " "
            };
            tokens.push((TokenKind::Comment, Cow::Owned(format!("//{space}{body}"))));
            continue;
        }
        if spans.names.contains(&token.range()) {
            text = expanded(text);
        }
        tokens.push((token.kind(), Cow::Borrowed(text)));
    }
    Structure {
        tokens,
        macro_edges,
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
            .all(|d| d["fix"]["applicability"] == "safe")
    );
    for (code, count) in [
        ("ABR001", 857),
        ("ABR002", 2),
        ("ABR003", 36),
        ("C001", 262),
    ] {
        assert_eq!(
            diagnostics.iter().filter(|d| d["code"] == code).count(),
            count,
            "{code}"
        );
    }
    assert_eq!(diagnostics.len(), 1157);
    test.run(&["check", "--fix"], b"", 0);
    let mut fixed_copies = Vec::new();
    for (path, source) in &originals {
        let fixed = fs::read_to_string(path).unwrap();
        assert!(
            structure(source, Pass::Fix) == structure(&fixed, Pass::Fix),
            "unexpected lint edit in {}",
            path.display()
        );
        fixed_copies.push(fixed);
    }
    test.run(&["format", "--exit-non-zero-on-format"], b"", 1);
    for ((path, _), source) in originals.iter().zip(&fixed_copies) {
        let formatted = fs::read_to_string(path).unwrap();
        assert!(
            source != &formatted,
            "expected layout changes in {}",
            path.display()
        );
        if path.ends_with("apc_ie.ado") {
            assert_eq!(formatted.lines().nth(1), Some("*! v1.2 24July2006 SSW"));
        }
        assert!(
            structure(source, Pass::Format) == structure(&formatted, Pass::Format),
            "unexpected formatting edit in {}",
            path.display()
        );
    }
    let saved: Vec<_> = originals
        .iter()
        .map(|(path, _)| fs::read(path).unwrap())
        .collect();
    for cmd in ["check", "format"] {
        let second = test.run(&[cmd, "--diff"], b"", 0);
        assert_eq!(second.stdout, b"");
    }
    test.run(&["check", "--fix", "--exit-non-zero-on-fix"], b"", 0);
    test.run(&["format", "--exit-non-zero-on-format"], b"", 0);
    for ((path, _), contents) in originals.iter().zip(saved) {
        assert_eq!(fs::read(path).unwrap(), contents);
    }
}
