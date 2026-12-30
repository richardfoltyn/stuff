use crate::{
    FormatNodeRule, StataFormatter,
    builders::{Separator, continuation, piece},
    comments::between,
    expression::{FormatExpr, FormatExprContinuation},
    options::MagicTrailingSemicolon,
    other::{
        option_argument::{FormatOptionArgument, option_continuation, options},
        plot::FormatPlot,
        weight::FormatWeight,
    },
};
use ruff_formatter::{format_args, prelude::*};
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::{Delimiter, Expr, Operator, StmtCommand, token::TokenKind as K};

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
        if node.plots.is_empty() {
            return arguments_with_options(node, args, f);
        }
        arguments(node, args, f)?;
        let mut items = node.options.as_slice();
        // Keep axis titles together after the other graph options.
        if let Some(i) = items
            .iter()
            .position(|o| matches!(&source[o.name], "xtitle" | "ytitle"))
        {
            options(&items[..i], Separator::Soft, f)?;
            items = &items[i..];
        }
        options(items, Separator::Soft, f)
    }
}

fn arguments_with_options(
    node: &StmtCommand,
    args: TextRange,
    f: &mut StataFormatter,
) -> FormatResult<()> {
    let head = format_with(|f| arguments(node, args, f));
    let Some((first, remaining)) = node.options.split_first() else {
        return head.fmt(f);
    };
    if f.context().preserve_line_breaks
        || f.context().delimiter == Delimiter::Semicolon
            && f.options().magic_trailing_semicolon() == MagicTrailingSemicolon::Ignore
    {
        group(&head).fmt(f)?;
        return options(&node.options, Separator::Soft, f);
    }
    let args_id = f.group_id("command_arguments");
    let wrapped = tag::Condition::if_group_breaks(args_id);
    let first = format_with(|f| FormatOptionArgument(Separator::Soft).fmt_fields(first, f));
    let Some((second, rest)) = remaining.split_first() else {
        group(&head).with_id(Some(args_id)).fmt(f)?;
        return conditional_group(&first, wrapped).fmt(f);
    };

    let head = head.memoized();
    let first = first.memoized();
    let second =
        format_with(|f| FormatOptionArgument(Separator::Soft).fmt_fields(second, f)).memoized();
    let rest = format_with(|f: &mut StataFormatter| {
        for item in rest {
            option_continuation(item, f)?;
        }
        Ok(())
    })
    .memoized();
    let packed = format_with(|f| {
        format_args!(
            group(&head).with_id(Some(args_id)),
            conditional_group(&first, wrapped),
            group(&second),
            rest
        )
        .fmt(f)
    });
    let source = f.context().source();
    if f.context()
        .comments
        .in_gap(node.range)
        .iter()
        .any(|&r| source[r].trim_end() != "///")
    {
        return packed.fmt(f);
    }
    // Prefer a break after the comma. If all options cannot share one
    // line, try leaving the first option inline before wrapping freely.
    best_fitting![
        format_args![head, first, second, rest],
        format_args![head, group(&first).should_expand(true), second, rest],
        format_args![head, first, group(&second).should_expand(true), rest],
        packed,
    ]
    .with_mode(BestFittingMode::AllLines)
    .fmt(f)
}

fn arguments(node: &StmtCommand, args: TextRange, f: &mut StataFormatter) -> FormatResult<()> {
    let source = f.context().source();
    let mut weights = node.weights.iter().peekable();
    let mut plots = node.plots.iter().peekable();
    let first_option = node.options.first().map(Ranged::start);
    let mut assignment = None;
    let mut tokens = f.context().significant(args).peekable();
    while let Some(token) = tokens.next() {
        let start = token.start();
        if start < f.context().cursor {
            continue;
        }
        if let Some(weight) = weights.next_if(|weight| weight.start() == start) {
            continuation(f, |sep, f| FormatWeight(sep).fmt_fields(weight, f))?;
        } else if let Some(plot) = plots.next_if(|plot| plot.start() == start) {
            FormatPlot.fmt_fields(plot, f)?;
        } else if Some(start) == first_option {
            break;
        } else if let Some(rhs) = &node.assignment
            && rhs.start() == start
        {
            let value = format_with(|f: &mut StataFormatter| {
                if matches!(rhs, Expr::Opaque(_)) {
                    // Group just the gap after '='. Ruff measures the following
                    // verbatim text up to its first newline without forcing a
                    // break merely because the value spans several lines.
                    let gap = TextRange::new(f.context().cursor, rhs.start());
                    continuation(f, |sep, f| between(gap, sep, f))?;
                    f.context_mut().cursor = rhs.start();
                    piece(rhs.range(), Separator::Keep, f)
                } else {
                    FormatExpr(Separator::Space).fmt_fields(rhs, f)
                }
            });
            if node.qualifier.is_some() && !f.context().preserve_line_breaks {
                let id = f.group_id("assignment");
                group(&value).with_id(Some(id)).fmt(f)?;
                assignment = Some(id);
            } else {
                value.fmt(f)?;
            }
        } else if token.kind() == K::Name
            && &source[token.range()] == "if"
            && let Some(expr) = &node.qualifier
            && !f.context().preserve_line_breaks
            && tokens
                .peek()
                .is_some_and(|next| next.start() == expr.start())
        {
            if matches!(expr, Expr::BinOp(binary) if matches!(binary.op, Operator::And | Operator::Or))
            {
                qualifier(token.range(), expr, f)?;
            } else {
                let condition = |sep, f: &mut StataFormatter| {
                    piece(token.range(), sep, f)?;
                    FormatExpr(Separator::Space).fmt_fields(expr, f)
                };
                if let Some(id) = assignment {
                    // Prefer breaking before if until the assignment itself wraps.
                    conditional_group(
                        &format_with(|f| condition(Separator::Soft, f)),
                        tag::Condition::if_group_breaks(id),
                    )
                    .fmt(f)?;
                } else {
                    continuation(f, condition)?;
                }
            }
        } else if let Some(expr) = [&node.expression, &node.qualifier]
            .into_iter()
            .flatten()
            .find(|expr| expr.start() == start)
        {
            FormatExpr(Separator::Space).fmt_fields(expr, f)?;
        } else if let Some(range) = node.varlist.filter(|r| r.start() == start) {
            varlist(range, node.assignment.is_some(), f)?;
        } else if let Some(in_range) = &node.in_range
            && in_range.start() == start
        {
            continuation(f, |sep, f| piece(in_range.range, sep, f))?;
        } else if let Some(path) = node.using
            && tokens
                .peek()
                .is_some_and(|next| next.start() == path.start())
        {
            // The token immediately before the filename is the using keyword.
            continuation(f, |sep, f| {
                piece(token.range(), sep, f)?;
                piece(path, Separator::Space, f)
            })?;
        } else {
            let separator = match token.kind() {
                K::Comma if first_option.is_some() => Separator::Tight,
                K::Equal if node.assignment.is_some() => Separator::Space,
                K::Name if node.assignment.is_some() && node.subcommand == Some(token.range()) => {
                    Separator::Space
                }
                K::Name if &source[token.range()] == "if" && node.qualifier.is_some() => {
                    Separator::Soft
                }
                _ => Separator::Keep,
            };
            piece(token.range(), separator, f)?;
        }
    }
    Ok(())
}

/// Prefer the entire qualifier on one line before splitting at logical operators.
fn qualifier(keyword: TextRange, expr: &Expr, f: &mut StataFormatter) -> FormatResult<()> {
    fn collect_terms<'a>(expr: &'a Expr, terms: &mut Vec<&'a Expr>) {
        if let Expr::BinOp(binary) = expr
            && matches!(binary.op, Operator::And | Operator::Or)
        {
            collect_terms(&binary.left, terms);
            collect_terms(&binary.right, terms);
        } else {
            terms.push(expr);
        }
    }

    let mut terms = Vec::new();
    collect_terms(expr, &mut terms);
    let marker = format_with(|f| piece(keyword, Separator::Soft, f)).memoized();
    let first = format_with(|f| FormatExpr(Separator::Space).fmt_fields(terms[0], f)).memoized();
    let rest = format_with(|f: &mut StataFormatter| {
        for term in &terms[1..] {
            FormatExprContinuation::BeforeOperator.fmt_fields(term, f)?;
        }
        Ok(())
    })
    .memoized();
    best_fitting![
        format_args![marker, first, rest],
        format_args![group(&marker).should_expand(true), first, rest],
        format_args![group(&format_args![marker, first]), rest],
    ]
    .with_mode(BestFittingMode::AllLines)
    .fmt(f)
}

fn varlist(range: TextRange, assignment: bool, f: &mut StataFormatter) -> FormatResult<()> {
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

    // Let the gap formatter preserve annotated and explicitly authored breaks.
    let mut terms = f.context().significant(range).peekable();
    while let Some(first) = terms.next() {
        let mut term = first.range();
        while let Some(token) = terms.next_if(|t| t.start() == term.end()) {
            term = term.cover(token.range());
        }
        // An assignment target can include a storage type. Keep it with
        // the name even when the expression after the equals sign wraps.
        if assignment || term.start() == range.start() {
            piece(term, Separator::Space, f)?;
        } else {
            continuation(f, |sep, f| piece(term, sep, f))?;
        }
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
            FormatWeight(Separator::Space).fmt_fields(weight, f)?;
            previous = Some(K::Rsqb);
            continue;
        }
        if let Some(option) = options.next_if(|opt| opt.start() == start) {
            // Punctuation starts a new run. Only consecutive options can
            // share a continuation without crossing declaration brackets.
            match previous {
                Some(K::Name) => option_continuation(option, f)?,
                Some(K::Lsqb) => FormatOptionArgument(Separator::Tight).fmt_fields(option, f)?,
                _ => FormatOptionArgument(Separator::Soft).fmt_fields(option, f)?,
            }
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
