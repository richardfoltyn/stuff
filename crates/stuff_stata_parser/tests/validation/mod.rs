//! Lossless tokenization and containment checks shared with generated inputs.
use ruff_text_size::{Ranged, TextLen, TextRange, TextSize};
use stuff_stata_ast::{
    Expr, InRange, ModModule, OptionArgument, Plot, Prefix, Stmt, Weight,
    visitor::{Visitor, walk_expr, walk_stmt},
};
use stuff_stata_parser::Parsed;

#[derive(Default)]
pub(super) struct Nodes<'a> {
    source: &'a str,
    parent: TextRange,
    pub(super) statements: Vec<&'a Stmt>,
    pub(super) opaque: Vec<TextRange>,
}

impl Nodes<'_> {
    fn optional(&self, range: Option<TextRange>) {
        if let Some(range) = range {
            self.check(&range);
        }
    }

    fn check(&self, node: &impl Ranged) {
        let _ = &self.source[node.range()];
        assert!(
            self.parent.contains_range(node.range()),
            "{:?} outside {:?}",
            node.range(),
            self.parent
        );
    }
}
impl<'a> Visitor<'a> for Nodes<'a> {
    fn visit_body(&mut self, body: &'a [Stmt]) {
        let mut end = self.parent.start();
        for stmt in body {
            assert!(end <= stmt.start());
            self.visit_stmt(stmt);
            end = stmt.end();
        }
    }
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
                self.check(&program.keyword);
                self.optional(program.define);
                self.optional(program.end);
            }
            Stmt::Block(block) => {
                self.check(&block.header);
                self.check(&block.keyword);
                self.optional(block.end);
            }
            Stmt::Protected(node) => {
                self.check(&node.header);
                for prefix in &node.prefixes {
                    assert!(node.header.contains_range(prefix.range));
                }
                self.check(&node.body);
                self.optional(node.end);
            }
            Stmt::Macro(node) => {
                self.check(&node.keyword);
                self.check(&node.name);
                self.optional(node.value);
            }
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
        let parent = std::mem::replace(&mut self.parent, prefix.range);
        self.check(&prefix.name);
        self.optional(prefix.arguments);
        self.parent = parent;
    }
    fn visit_option(&mut self, option: &'a OptionArgument) {
        self.check(option);
        let parent = std::mem::replace(&mut self.parent, option.range);
        self.check(&option.name);
        self.optional(option.argument);
        self.parent = parent;
    }
    fn visit_plot(&mut self, plot: &'a Plot) {
        self.check(plot);
        let parent = std::mem::replace(&mut self.parent, plot.range);
        self.check(&plot.name);
        if let Some(expr) = &plot.expression {
            self.visit_expr(expr);
        }
        for option in &plot.options {
            self.visit_option(option);
        }
        self.parent = parent;
    }
    fn visit_weight(&mut self, weight: &'a Weight) {
        self.check(weight);
        let parent = std::mem::replace(&mut self.parent, weight.range);
        for name in &weight.names {
            self.check(name);
        }
        if let Some(expr) = &weight.expression {
            self.visit_expr(expr);
        }
        self.parent = parent;
    }
    fn visit_in_range(&mut self, range: &'a InRange) {
        self.check(range);
        let parent = std::mem::replace(&mut self.parent, range.range);
        self.visit_expr(&range.first);
        if let Some(last) = &range.last {
            self.visit_expr(last);
        }
        self.parent = parent;
    }
}

pub(super) fn reconstruct<T>(source: &str, parsed: &Parsed<T>) {
    let mut end = TextSize::default();
    let mut reconstructed = String::new();
    for token in parsed.tokens() {
        assert_eq!(token.start(), end);
        assert!(!token.range().is_empty());
        reconstructed.push_str(&source[token.range()]);
        end = token.end();
    }
    assert_eq!(source, reconstructed);
    assert!(parsed.errors().is_sorted_by_key(Ranged::start));
    for error in parsed.errors() {
        let _ = &source[error.range()];
    }
}

pub(super) fn validate_module<'a>(source: &'a str, module: &'a ModModule) -> Nodes<'a> {
    assert_eq!(module.range, TextRange::up_to(source.text_len()));
    let mut nodes = Nodes {
        source,
        parent: module.range,
        ..Nodes::default()
    };
    nodes.visit_body(&module.body);
    nodes.opaque.sort_unstable_by_key(Ranged::start);
    nodes
}
