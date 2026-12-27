//! An independent check of the actual bytes written by the CLI. Pair each
//! statement with its body size so equal preorder traversals cannot hide
//! changes in nesting. `ComparableExpr` includes opaque expression bytes.
use anyhow::{Result, ensure};
use ruff_text_size::Ranged;
use stuff_stata_ast::{
    BlockKind, Delimiter, Expr, MacroKind, ProtectedKind, Stmt,
    comparable::ComparableExpr,
    token::{TokenKind, Tokens},
    visitor::{self, Visitor},
};
use stuff_stata_formatter::{StataFormatOptions, format_module_source};
use stuff_stata_parser::parse_module;

#[derive(PartialEq)]
enum Node<'a> {
    Program(&'a str, usize),
    Block(BlockKind, usize),
    If,
    Macro(MacroKind, &'a str),
    Directive(Delimiter),
    Command(&'a str),
    VarlistToken(&'a str, bool),
    Protected(ProtectedKind, &'a str),
    Opaque(&'a str),
    Expression(ComparableExpr<'a>),
}

struct Structure<'a> {
    source: &'a str,
    tokens: &'a Tokens,
    nodes: Vec<Node<'a>>,
}

impl<'a> Visitor<'a> for Structure<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        let text = self.source;
        self.nodes.push(match stmt {
            Stmt::Program(p) => Node::Program(&text[p.name], p.body.len()),
            Stmt::Block(b) => Node::Block(b.kind, b.body.len()),
            Stmt::If(_) => Node::If,
            // A literal macro stores its tail verbatim, including spaces.
            Stmt::Macro(m) => Node::Macro(
                m.kind,
                &text[if m.expression.is_none() {
                    m.range
                } else {
                    m.name
                }],
            ),
            Stmt::Directive(d) => Node::Directive(d.delimiter),
            Stmt::Command(c) => Node::Command(&text[c.name]),
            Stmt::Protected(p) => Node::Protected(p.kind, &text[p.range]),
        });
        if let Stmt::Command(c) = stmt {
            self.nodes
                .extend(c.opaque.iter().map(|&r| Node::Opaque(&text[r])));
            // Inside a variable list, a joined wildcard and a separate
            // wildcard select different variables even with identical tokens.
            if let Some(range) = c.varlist {
                let mut end = None;
                for t in self
                    .tokens
                    .in_range(range)
                    .iter()
                    .filter(|t| !t.kind().is_trivia())
                {
                    self.nodes
                        .push(Node::VarlistToken(&text[t.range()], end == Some(t.start())));
                    end = Some(t.end());
                }
            }
        }
        visitor::walk_stmt(self, stmt);
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        self.nodes
            .push(Node::Expression(ComparableExpr(expr, self.source)));
    }
}

fn significant<'a>(
    tokens: &'a Tokens,
    text: &'a str,
) -> impl Iterator<Item = (TokenKind, &'a str, bool)> {
    let mut previous = None;
    tokens.iter().filter_map(move |token| {
        let kind = token.kind();
        if kind.is_trivia() || kind == TokenKind::Newline {
            return None;
        }
        let joined = previous.is_some_and(|(end, was_macro)| {
            (was_macro || kind.is_macro()) && !kind.is_boundary() && end == token.start()
        });
        previous = (!kind.is_boundary()).then_some((token.end(), kind.is_macro()));
        Some((kind, &text[token.range()], joined))
    })
}

pub(super) fn equivalent(source: &str, output: &str) -> Result<()> {
    let before = parse_module(source)?;
    let after = parse_module(output)?;
    let mut left = Structure {
        source,
        tokens: before.tokens(),
        nodes: Vec::new(),
    };
    let mut right = Structure {
        source: output,
        tokens: after.tokens(),
        nodes: Vec::new(),
    };
    left.visit_body(before.suite());
    right.visit_body(after.suite());
    ensure!(
        left.nodes == right.nodes,
        "changed structure or protected bytes"
    );
    ensure!(
        significant(before.tokens(), source).eq(significant(after.tokens(), output)),
        "changed non-layout tokens or macro adjacency"
    );
    // Also check the complete write against the isolated library API, including
    // suppressed regions and unparsed command text, even for apparently clean files.
    let expected = format_module_source(source, StataFormatOptions::default())?;
    ensure!(
        expected.as_code() == output,
        "CLI and library outputs differ"
    );
    Ok(())
}

#[test]
fn detect_changes_to_structure_and_protected_bytes() {
    assert!(equivalent("gen x=1+2", "gen x = 1 + 2\n").is_ok());
    for (before, after) in [
        ("display 1\ndisplay 2", "display 1 display 2"),
        ("input x\n1\nend", "input x\n 1\nend"),
        ("mata: a=1", "mata: a = 1"),
        ("local note raw  text", "local note raw text"),
        ("sum x* y\n", "sum x * y\n"),
        ("display `x'y\n", "display `x' y\n"),
        ("custom a  b\n", "custom a b\n"),
        ("// fmt: off\ngen x=1\n", "// fmt: off\ngen x = 1\n"),
        ("egen z = rowtotal(x* y)", "egen z = rowtotal(x * y)"),
    ] {
        assert!(equivalent(before, after).is_err());
    }
}
