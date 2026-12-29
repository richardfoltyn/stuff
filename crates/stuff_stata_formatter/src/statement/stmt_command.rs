use crate::{
    FormatNodeRule, StataFormatter,
    builders::{Separator, piece},
    comments::between,
    expression::FormatExpr,
    other::{
        option_argument::{FormatOptionArgument, options},
        plot::FormatPlot,
        weight::FormatWeight,
    },
};
use ruff_formatter::prelude::*;
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::{StmtCommand, token::TokenKind as K};

pub(super) struct FormatStmtCommand;

impl FormatNodeRule<StmtCommand> for FormatStmtCommand {
    fn fmt_fields(&self, node: &StmtCommand, f: &mut StataFormatter) -> FormatResult<()> {
        let source = f.context().source();
        let declaration = &source[node.name] == "syntax";
        if node
            .opaque
            .iter()
            .any(|&r| !declaration || &source[r] != "*")
            || declaration
                && f.context()
                    .significant(node.range)
                    .any(|t| t.kind().is_macro())
        {
            return piece(node.range, Separator::Keep, f);
        }
        for prefix in &node.prefixes {
            piece(
                prefix.range,
                if prefix.start() == node.start() {
                    Separator::Keep
                } else {
                    Separator::Space
                },
                f,
            )?;
        }
        piece(
            node.name,
            if node.prefixes.is_empty() {
                Separator::Keep
            } else {
                Separator::Space
            },
            f,
        )?;
        let Some(args) = node.arguments else {
            return Ok(());
        };
        if declaration {
            return syntax(node, args, f);
        }
        let head = format_with(|f| arguments(node, args, f));
        if node.options.is_empty() || !node.plots.is_empty() {
            head.fmt(f)?;
        } else {
            // Prefer a break after the option comma before splitting clauses.
            group(&head).fmt(f)?;
        }
        let mut items = node.options.as_slice();
        if !node.plots.is_empty() {
            // Keep axis titles together after the other graph options.
            if let Some(i) = items
                .iter()
                .position(|o| matches!(&source[o.name], "xtitle" | "ytitle"))
            {
                options(&items[..i], Separator::Soft, f)?;
                items = &items[i..];
            }
        }
        options(items, Separator::Soft, f)
    }
}

fn arguments(node: &StmtCommand, args: TextRange, f: &mut StataFormatter) -> FormatResult<()> {
    let source = f.context().source();
    let mut weights = node.weights.iter().peekable();
    let mut plots = node.plots.iter().peekable();
    let first_option = node.options.first().map(Ranged::start);
    for token in f.context().significant(args) {
        let start = token.start();
        if start < f.context().cursor {
            continue;
        }
        if let Some(weight) = weights.next_if(|weight| weight.start() == start) {
            FormatWeight.fmt_fields(weight, f)?;
        } else if let Some(plot) = plots.next_if(|plot| plot.start() == start) {
            FormatPlot.fmt_fields(plot, f)?;
        } else if Some(start) == first_option {
            break;
        } else if let Some(expr) = [&node.assignment, &node.expression, &node.qualifier]
            .into_iter()
            .flatten()
            .find(|expr| expr.start() == start)
        {
            FormatExpr(Separator::Space).fmt_fields(expr, f)?;
        } else if let Some(range) = node.varlist.filter(|r| r.start() == start) {
            varlist(range, f)?;
        } else if let Some(in_range) = &node.in_range
            && in_range.start() == start
        {
            piece(in_range.range, Separator::Soft, f)?;
        } else if let Some(range) = node.using.filter(|r| r.start() == start) {
            piece(range, Separator::Space, f)?;
        } else {
            let separator = match token.kind() {
                K::Comma if first_option.is_some() => Separator::Tight,
                K::Equal if node.assignment.is_some() => Separator::Space,
                K::Name if node.assignment.is_some() && node.subcommand == Some(token.range()) => {
                    Separator::Space
                }
                K::Name
                    if &source[token.range()] == "if" && node.qualifier.is_some()
                        || &source[token.range()] == "using" && node.using.is_some() =>
                {
                    Separator::Soft
                }
                _ => Separator::Keep,
            };
            piece(token.range(), separator, f)?;
        }
    }
    Ok(())
}

fn varlist(range: TextRange, f: &mut StataFormatter) -> FormatResult<()> {
    // Whitespace separates names. Keep ranges, wildcards, factor operators,
    // grouped lists and time-series notation intact.
    let tokens = f.context().tokens().in_range(range);
    if tokens.iter().any(|t| {
        !matches!(
            t.kind(),
            K::Name
                | K::Number
                | K::Operator
                | K::Other
                | K::Whitespace
                | K::NonLogicalNewline
                | K::Continuation
        )
    }) {
        return piece(range, Separator::Space, f);
    }

    if f.context().preserve_line_breaks {
        for token in f.context().significant(range) {
            let separator = if token.start() == f.context().cursor {
                Separator::Tight
            } else {
                Separator::Space
            };
            piece(token.range(), separator, f)?;
        }
        return Ok(());
    }

    // Let the gap formatter keep annotated breaks and indent the following
    // term. Bare continuations can reflow within each run of terms.
    let source = f.context().source();
    for run in
        tokens.split(|t| t.kind() == K::Continuation && source[t.range()].trim_end() != "///")
    {
        let mut terms = run.iter().filter(|t| !t.kind().is_trivia()).peekable();
        let Some(start) = terms.peek().map(Ranged::start) else {
            continue;
        };
        between(
            TextRange::new(f.context().cursor, start),
            Separator::Space,
            f,
        )?;
        f.context_mut().cursor = start;
        let mut fill = f.fill();
        while let Some(first) = terms.next() {
            let mut term = first.range();
            while let Some(token) = terms.next_if(|t| t.start() == term.end()) {
                term = term.cover(token.range());
            }
            fill.entry(
                &Separator::Soft,
                &format_with(|f| piece(term, Separator::Tight, f)),
            );
        }
        fill.finish()?;
    }
    Ok(())
}

fn syntax(node: &StmtCommand, args: TextRange, f: &mut StataFormatter) -> FormatResult<()> {
    let source = f.context().source();
    let mut weights = node.weights.iter().peekable();
    let mut options = node.options.iter().peekable();
    let mut previous = None;
    for token in f.context().significant(args) {
        let start = token.start();
        if start < f.context().cursor {
            continue;
        }
        if let Some(weight) = weights.next_if(|weight| weight.start() == start) {
            FormatWeight.fmt_fields(weight, f)?;
            previous = Some(K::Rsqb);
            continue;
        }
        if let Some(option) = options.next_if(|opt| opt.start() == start) {
            let sep = if previous == Some(K::Lsqb) {
                Separator::Tight
            } else {
                Separator::Soft
            };
            FormatOptionArgument(sep).fmt_fields(option, f)?;
            previous = Some(K::Name);
            continue;
        }
        let sep = match token.kind() {
            K::Comma | K::Rsqb => Separator::Tight,
            K::Lsqb
                if previous == Some(K::Comma)
                    || options.peek().is_some()
                        && previous == Some(K::Name)
                        && node.options.first().is_some_and(|o| o.start() < start) =>
            {
                Separator::Soft
            }
            K::Lsqb => Separator::Space,
            K::Operator if &source[token.range()] == "*" && previous != Some(K::Lsqb) => {
                Separator::Soft
            }
            _ if previous == Some(K::Lsqb) => Separator::Tight,
            _ if previous.is_none() => Separator::Space,
            _ => Separator::Keep,
        };
        piece(token.range(), sep, f)?;
        previous = Some(token.kind());
    }
    Ok(())
}
