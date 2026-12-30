use crate::{comments::Comments, other::option_argument::simple_argument};
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::{
    Expr, ModModule, OptionArgument, Stmt, StmtCommand,
    comparable::ComparableExpr,
    token::{TokenKind as K, Tokens},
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
            if body.starts_with("fmt:") || stuff_stata_index::noqa_suffix(body).is_some() {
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

/// Compare corresponding fields in the two trees. A flat traversal can
/// lose nesting or move an expression from one command clause to another.
#[derive(Clone, Copy)]
struct Tree<'a> {
    source: &'a str,
    tokens: &'a Tokens,
}

impl<'a> Tree<'a> {
    fn expression(self, expr: Option<&'a Expr>) -> Option<ComparableExpr<'a>> {
        expr.map(|e| ComparableExpr(e, self.source))
    }

    fn options(
        self,
        options: &'a [OptionArgument],
    ) -> impl Iterator<Item = (&'a str, Option<&'a str>)> {
        options.iter().map(move |o| {
            let argument = o.argument.map(|range| {
                let content =
                    simple_argument(self.tokens.in_range(range)).map_or(range, |(_, body, _)| body);
                &self.source[content]
            });
            (&self.source[o.name], argument)
        })
    }

    // In a varlist the difference between x* and x * is observable.
    // Compare joins within terms while allowing layout changes between them.
    fn varlist(self, range: Option<TextRange>) -> impl Iterator<Item = (&'a str, bool)> {
        let mut previous = None;
        range
            .into_iter()
            .flat_map(move |r| self.tokens.in_range(r))
            .filter_map(move |token| {
                if token.kind().is_trivia() {
                    return None;
                }
                let joined = previous == Some(token.start());
                previous = Some(token.end());
                Some((&self.source[token.range()], joined))
            })
    }

    fn raw_arguments(self, command: &StmtCommand) -> Option<&'a str> {
        let args = command.arguments?;
        if command.varlist.is_some()
            || command.expression.is_some()
            || command.assignment.is_some()
            || command.qualifier.is_some()
            || command.in_range.is_some()
            || !command.weights.is_empty()
            || !command.plots.is_empty()
            || &self.source[command.name] == "syntax"
        {
            return None;
        }
        let Some(start) = command
            .using
            .map(TextRange::start)
            .or_else(|| command.options.first().map(Ranged::start))
        else {
            return Some(&self.source[args]);
        };
        // Skip the clause marker (`using` or the option comma) and its
        // surrounding trivia. The preceding arguments are still literal.
        let last = self
            .tokens
            .in_range(TextRange::new(args.start(), start))
            .iter()
            .rev()
            .filter(|t| !t.kind().is_trivia())
            .nth(1)?;
        Some(&self.source[TextRange::new(args.start(), last.end())])
    }

    fn same_command(self, a: &'a StmtCommand, other: Self, b: &'a StmtCommand) -> bool {
        let left = |r| &self.source[r];
        let right = |r| &other.source[r];
        left(a.name) == right(b.name)
            && a.subcommand.map(left) == b.subcommand.map(right)
            && self.raw_arguments(a) == other.raw_arguments(b)
            && a.opaque
                .iter()
                .copied()
                .map(left)
                .eq(b.opaque.iter().copied().map(right))
            && self.varlist(a.varlist).eq(other.varlist(b.varlist))
            && self.expression(a.expression.as_ref()) == other.expression(b.expression.as_ref())
            && self.expression(a.assignment.as_ref()) == other.expression(b.assignment.as_ref())
            && self.expression(a.qualifier.as_ref()) == other.expression(b.qualifier.as_ref())
            && a.in_range.as_ref().map(|r| left(r.range))
                == b.in_range.as_ref().map(|r| right(r.range))
            && a.using.map(left) == b.using.map(right)
            && self.options(&a.options).eq(other.options(&b.options))
            && a.weights.len() == b.weights.len()
            && a.weights.iter().zip(&b.weights).all(|(a, b)| {
                a.declaration == b.declaration
                    && a.names
                        .iter()
                        .copied()
                        .map(left)
                        .eq(b.names.iter().copied().map(right))
                    && self.expression(a.expression.as_ref())
                        == other.expression(b.expression.as_ref())
            })
            && a.plots.len() == b.plots.len()
            && a.plots.iter().zip(&b.plots).all(|(a, b)| {
                left(a.name) == right(b.name)
                    && self.options(&a.options).eq(other.options(&b.options))
                    && self.expression(a.expression.as_ref())
                        == other.expression(b.expression.as_ref())
            })
    }

    fn same_body(self, a: &'a [Stmt], other: Self, b: &'a [Stmt]) -> bool {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(a, b)| self.same_statement(a, other, b))
    }

    fn same_statement(self, a: &'a Stmt, other: Self, b: &'a Stmt) -> bool {
        if !a
            .prefixes()
            .iter()
            .map(|p| &self.source[p.name])
            .eq(b.prefixes().iter().map(|p| &other.source[p.name]))
        {
            return false;
        }
        match (a, b) {
            (Stmt::Command(a), Stmt::Command(b)) => self.same_command(a, other, b),
            (Stmt::Block(a), Stmt::Block(b)) => {
                a.kind == b.kind
                    && self.expression(a.condition.as_ref())
                        == other.expression(b.condition.as_ref())
                    && self.same_body(&a.body, other, &b.body)
            }
            (Stmt::Program(a), Stmt::Program(b)) => {
                if a.end.is_none() || b.end.is_none() {
                    a.end == b.end && self.source[a.header] == other.source[b.header]
                } else {
                    self.source[a.name] == other.source[b.name]
                        && self.same_body(&a.body, other, &b.body)
                }
            }
            (Stmt::If(a), Stmt::If(b)) => {
                self.expression(a.condition.as_ref()) == other.expression(b.condition.as_ref())
                    && self.same_statement(&a.body, other, &b.body)
            }
            (Stmt::Macro(a), Stmt::Macro(b)) => {
                a.kind == b.kind
                    && self.source[a.name] == other.source[b.name]
                    && self.expression(a.expression.as_ref())
                        == other.expression(b.expression.as_ref())
                    && (a.expression.is_some() || self.source[a.range] == other.source[b.range])
            }
            (Stmt::Protected(a), Stmt::Protected(b)) => {
                a.kind == b.kind && self.source[a.range] == other.source[b.range]
            }
            (Stmt::Directive(a), Stmt::Directive(b)) => a.delimiter == b.delimiter,
            _ => false,
        }
    }

    fn suppressed(self) -> Vec<&'a str> {
        if !self.source.contains("fmt:") {
            return Vec::new();
        }
        let index = Indexer::from_tokens(self.tokens, self.source);
        Comments::from_tokens(&index, self.tokens, self.source)
            .suppressed_ranges()
            .iter()
            .map(|&r| &self.source[r])
            .collect()
    }
}

pub(super) fn equivalent(
    before: &Parsed<ModModule>,
    source: &str,
    after: &Parsed<ModModule>,
    output: &str,
) -> bool {
    let a = Tree {
        source,
        tokens: before.tokens(),
    };
    let b = Tree {
        source: output,
        tokens: after.tokens(),
    };
    significant_tokens(before, source).eq(significant_tokens(after, output))
        && a.same_body(before.suite(), b, after.suite())
        && a.suppressed() == b.suppressed()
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
            (
                "levelsof x, separate(a ( b ))",
                "levelsof x, separate(a (b))",
            ),
            ("graph bar y, title( ( a ) )", "graph bar y, title(( a ))"),
            ("graph bar y, title(a  b)", "graph bar y, title(a b)"),
            (
                "twoway (scatter y x, mlabel(a ( b )))",
                "twoway (scatter y x, mlabel(a (b)))",
            ),
            ("generate x = 1 + 2", "generate x = 1 - 2"),
            (
                "egen z = rowtotal(x* other)",
                "egen z = rowtotal(x * other)",
            ),
            ("egen z = std(y+1)", "egen z = std(y + 1)"),
            ("sum x", "summarize x"),
            ("sum x* other", "sum x * other"),
            ("sum x1-x4", "sum x1 - x4"),
            ("reg y i.group", "reg y i. group"),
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
            ("program p,  plugin", "program p, plugin"),
            ("display x // a note", "display x // a  note"),
            ("custom a  b", "custom a b"),
            ("do f.do (a , b), nostop", "do f.do (a, b), nostop"),
            (
                "run f.do [a , b], /* note */ nostop",
                "run f.do [a, b], /* note */ nostop",
            ),
            (
                "graph twoway (scatter y x, title(a , b)), name(g)",
                "graph twoway (scatter y x, title(a, b)), name(g)",
            ),
            (
                "export delimited a  b using f.csv, replace",
                "export delimited a b using f.csv, replace",
            ),
            ("matrix M = (1, 2)", "matrix M = (1, 3)"),
            ("input x\n1\nend", "input x\n  1\nend"),
            ("mata: a=1", "mata: a = 1"),
        ] {
            assert!(!same(input, invalid), "{input} -> {invalid}");
        }
    }
}
