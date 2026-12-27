use crate::comments::Comments;
use ruff_text_size::Ranged;
use std::mem::{Discriminant, discriminant};
use stuff_stata_ast::{
    Expr, ModModule, Stmt,
    token::TokenKind as K,
    visitor::{self, Visitor},
};
use stuff_stata_index::Indexer;
use stuff_stata_parser::Parsed;

/// A newline only terminates a statement if that line has code. Record this
/// on the next token, so blank lines and the final newline do not matter.
/// Semicolons, directives and annotated continuations remain literal tokens.
fn significant_tokens<'a>(
    parsed: &'a Parsed<ModModule>,
    source: &'a str,
) -> impl Iterator<Item = (K, &'a str, bool, bool, &'a str)> {
    let mut in_statement = false;
    let mut previous = None;
    let mut line_start = 0;
    let tokens = parsed.tokens();
    tokens.iter().enumerate().filter_map(move |(i, t)| {
        let kind = t.kind();
        let start = t.start().to_usize();
        let raw = &source[t.range()];
        match kind {
            K::Whitespace => return None,
            K::NonLogicalNewline | K::Newline => {
                if kind == K::Newline {
                    in_statement = false;
                }
                line_start = t.end().to_usize();
                return None;
            }
            K::Continuation
                if in_statement
                    && raw.trim_end() == "///"
                    && tokens[i + 1..]
                        .iter()
                        .find(|t| !t.kind().is_trivia())
                        .is_some_and(|t| !t.kind().is_boundary()) =>
            {
                return None;
            }
            _ => {}
        }
        let joined = previous.is_some_and(|(prev, end): (K, usize)| {
            (prev.is_macro()
                || kind.is_macro()
                || prev == K::BlockComment
                || kind == K::BlockComment)
                && end == start
                && kind != K::Semicolon
                && in_statement
        });
        let metadata = if kind == K::StarComment && raw.starts_with("*!") {
            &source[line_start..start]
        } else {
            ""
        };
        let text = if kind == K::Comment {
            let body = raw[2..].trim_matches([' ', '\t']);
            if body.starts_with("fmt:") || crate::comments::is_noqa(body) {
                raw
            } else {
                body
            }
        } else {
            raw
        };
        let result = (kind, text, in_statement, joined, metadata);
        if !kind.is_trivia() {
            in_statement = kind != K::Semicolon;
        }
        previous = Some((kind, t.end().to_usize()));
        Some(result)
    })
}

/// Token equality alone misses changes such as turning a raw expression
/// into a function call by joining a name to an opening parenthesis.
#[derive(PartialEq, Eq)]
struct Structure<'a> {
    statements: Vec<Discriminant<Stmt>>,
    expressions: Vec<Discriminant<Expr>>,
    verbatim: Vec<&'a str>,
}

struct Normalizer<'a> {
    source: &'a str,
    structure: Structure<'a>,
}

impl<'a> Visitor<'a> for Normalizer<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        self.structure.statements.push(discriminant(stmt));
        match stmt {
            Stmt::Command(c) => {
                self.structure
                    .verbatim
                    .extend(c.opaque.iter().map(|&r| &self.source[r]));
                // Raw argument lists (display directives, matrix literals,
                // etc.) have no grammar that licenses whitespace changes.
                if c.varlist.is_none()
                    && c.expression.is_none()
                    && c.assignment.is_none()
                    && c.qualifier.is_none()
                    && c.in_range.is_none()
                    && c.using.is_none()
                    && c.weights.is_empty()
                    && c.options.is_empty()
                    && c.plots.is_empty()
                    && &self.source[c.name] != "syntax"
                    && let Some(args) = c.arguments
                {
                    self.structure.verbatim.push(&self.source[args]);
                }
            }
            Stmt::Protected(_) => self.structure.verbatim.push(&self.source[stmt.range()]),
            Stmt::Macro(m) if m.expression.is_none() => {
                self.structure.verbatim.push(&self.source[m.range]);
            }
            _ => {}
        }
        visitor::walk_stmt(self, stmt);
    }
    fn visit_expr(&mut self, expr: &'a Expr) {
        self.structure.expressions.push(discriminant(expr));
        if let Expr::Opaque(node) = expr {
            self.structure.verbatim.push(&self.source[node.range]);
        }
        visitor::walk_expr(self, expr);
    }
}

fn structure<'a>(parsed: &'a Parsed<ModModule>, source: &'a str) -> Structure<'a> {
    let mut normalizer = Normalizer {
        source,
        structure: Structure {
            statements: Vec::new(),
            expressions: Vec::new(),
            verbatim: Vec::new(),
        },
    };
    normalizer.visit_body(parsed.suite());
    if source.contains("fmt:") {
        let index = Indexer::from_tokens(parsed.tokens(), source);
        let comments = Comments::from_tokens(&index, parsed.tokens(), source);
        normalizer
            .structure
            .verbatim
            .extend(comments.suppressed_ranges().iter().map(|&r| &source[r]));
    }
    normalizer.structure
}

pub(super) fn equivalent(
    before: &Parsed<ModModule>,
    source: &str,
    after: &Parsed<ModModule>,
    output: &str,
) -> bool {
    significant_tokens(before, source).eq(significant_tokens(after, output))
        && structure(before, source) == structure(after, output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use stuff_stata_parser::parse_module;

    #[test]
    fn only_layout_changes_are_permitted() {
        let same = |a, b| equivalent(&parse_module(a).unwrap(), a, &parse_module(b).unwrap(), b);
        assert!(same(
            "gen x=1+2 //add\n",
            "gen x = 1 ///\n    + 2  // add\n\n"
        ));
        assert!(same(
            "#d ;\nassert 1;\n#d cr",
            "#d ;\nassert 1\n    ;\n#d cr\n"
        ));
        for (input, invalid) in [
            ("generate x = 1 + 2", "generate x = 1 - 2"),
            (
                "egen z = rowtotal(x* other)",
                "egen z = rowtotal(x * other)",
            ),
            ("egen z = std(y+1)", "egen z = std(y + 1)"),
            ("sum x", "summarize x"),
            ("*note", "// note"),
            ("*! version", "    *! version"),
            ("display 1 // note", "display 1\n// note"),
            ("display 1", "display 1 ///\n"),
            ("display 1  2", "display 1 2"),
            ("// fmt: off\ngen x=1", "// fmt: off\ngen x = 1"),
            ("display 1 /// note\n  +2", "display 1 ///\n  +2"),
            ("display 1\ndisplay 2", "display 1 ///\ndisplay 2"),
            ("#d ;\ncount; count;", "#d ;\ncount count;"),
            ("sum/*note*/marize x", "sum /*note*/marize x"),
            ("generate x = y/*a*/+1", "generate x = y /*a*/+1"),
            ("gen x=$NAME+1", "gen x=$NAME +1"),
            ("gen x=$NAME", "gen x=${NAME}"),
            ("local a   raw text", "local a raw text"),
            ("display x // a note", "display x // a  note"),
            ("custom a  b", "custom a b"),
            ("matrix M = (1, 2)", "matrix M = (1, 3)"),
            ("input x\n1\nend", "input x\n  1\nend"),
            ("mata: a=1", "mata: a = 1"),
        ] {
            assert!(!same(input, invalid), "{input} -> {invalid}");
        }
    }
}
