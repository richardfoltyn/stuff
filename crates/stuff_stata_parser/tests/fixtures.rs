use ruff_source_file::{LineIndex, OneIndexed};
use ruff_text_size::{Ranged, TextLen, TextRange, TextSize};
use std::fmt::Write;
use stuff_stata_ast::{
    Delimiter, Expr, InRange, ModModule, OptionArgument, Prefix, ProtectedKind, Stmt, Weight,
    token::TokenKind,
    visitor::{Visitor, walk_expr, walk_stmt},
};
use stuff_stata_index::Indexer;
use stuff_stata_parser::{ParseOptions, Parsed, parse_module, parse_unchecked};
mod ssc;

#[derive(Default)]
struct Nodes<'a> {
    parent: TextRange,
    statements: Vec<&'a Stmt>,
    opaque: Vec<TextRange>,
}

impl Nodes<'_> {
    fn check(&self, node: &impl Ranged) {
        assert!(
            self.parent.contains_range(node.range()),
            "{:?} outside {:?}",
            node.range(),
            self.parent
        );
    }
}
impl<'a> Visitor<'a> for Nodes<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        self.check(stmt);
        self.statements.push(stmt);
        let parent = std::mem::replace(&mut self.parent, stmt.range());
        match stmt {
            Stmt::Command(command) => {
                self.check(&command.name);
                for range in command
                    .arguments
                    .iter()
                    .chain(&command.subcommand)
                    .chain(&command.varlist)
                    .chain(&command.using)
                    .chain(&command.opaque)
                {
                    self.check(range);
                }
                self.opaque.extend(&command.opaque);
            }
            Stmt::Program(program) => {
                self.check(&program.header);
                self.check(&program.name);
            }
            Stmt::Block(block) => self.check(&block.header),
            Stmt::Protected(node) => {
                self.check(&node.header);
                self.check(&node.body);
            }
            Stmt::Macro(node) => self.check(&node.name),
            Stmt::If(_) | Stmt::Directive(_) => {}
        }
        walk_stmt(self, stmt);
        self.parent = parent;
    }
    fn visit_expr(&mut self, expr: &'a Expr) {
        self.check(expr);
        if matches!(expr, Expr::Opaque(_)) {
            self.opaque.push(expr.range());
        }
        let parent = std::mem::replace(&mut self.parent, expr.range());
        walk_expr(self, expr);
        self.parent = parent;
    }
    fn visit_prefix(&mut self, prefix: &'a Prefix) {
        self.check(prefix);
    }
    fn visit_option(&mut self, option: &'a OptionArgument) {
        self.check(option);
    }
    fn visit_weight(&mut self, weight: &'a Weight) {
        self.check(weight);
        for name in &weight.names {
            assert!(weight.range.contains_range(*name));
        }
        if let Some(expr) = &weight.expression {
            self.visit_expr(expr);
        }
    }
    fn visit_in_range(&mut self, range: &'a InRange) {
        self.check(range);
        self.visit_expr(&range.first);
        if let Some(last) = &range.last {
            self.visit_expr(last);
        }
    }
}

fn reconstruct<T>(source: &str, parsed: &Parsed<T>) {
    let mut end = TextSize::default();
    let mut reconstructed = String::new();
    for token in parsed.tokens() {
        assert_eq!(token.start(), end);
        assert!(!token.range().is_empty());
        reconstructed.push_str(&source[token.range()]);
        end = token.end();
    }
    assert_eq!(source, reconstructed);
}

fn validate<'a>(source: &str, parsed: &'a Parsed<ModModule>) -> Nodes<'a> {
    reconstruct(source, parsed);
    validate_module(source, parsed.syntax())
}

fn validate_module<'a>(source: &str, module: &'a ModModule) -> Nodes<'a> {
    assert_eq!(module.range, TextRange::up_to(source.text_len()));
    let mut nodes = Nodes {
        parent: module.range,
        ..Nodes::default()
    };
    nodes.visit_body(&module.body);
    nodes.opaque.sort_unstable_by_key(Ranged::start);
    for range in &nodes.opaque {
        assert!(!range.is_empty() && range.len() < source.text_len());
        assert!(
            source
                .get(range.start().to_usize()..range.end().to_usize())
                .is_some()
        );
    }
    nodes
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
