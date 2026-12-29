use crate::{
    FormatNodeRule, StataFormatter,
    builders::{Separator, piece, punctuation},
    comments::between,
    expression::FormatExpr,
    options::MagicTrailingSemicolon,
    other::{
        option_argument::{FormatOptionArgument, options},
        plot::FormatPlot,
        weight::FormatWeight,
    },
};
use ruff_formatter::{format_args, prelude::*};
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::{
    Delimiter, Expr, Operator, StmtCommand,
    token::{Token, TokenKind as K},
};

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
        if !node.options.is_empty() && node.plots.is_empty() {
            // Keep the break after the comma when the arguments fit. Once
            // they wrap, measure the first option against the remaining space.
            let args_id = f.group_id("command_arguments");
            group(&head).with_id(Some(args_id)).fmt(f)?;
            if let [item] = node.options.as_slice()
                && !f.context().preserve_line_breaks
                && !can_break_before_option(f)
                && option_ends_line(node, f)
            {
                let snapshot = f.state_snapshot();
                let cursor = f.context().cursor;
                let start = f.elements().len();
                FormatOptionArgument(Separator::Space).fmt_fields(item, f)?;
                if keep_inline(&f.elements()[start..], f.context().delimiter) {
                    return Ok(());
                }
                f.restore_state_snapshot(snapshot);
                f.context_mut().cursor = cursor;
            }
            if f.context().delimiter == Delimiter::Semicolon
                && f.options().magic_trailing_semicolon() == MagicTrailingSemicolon::Ignore
            {
                return options(&node.options, Separator::Soft, f);
            }
            for (i, item) in node.options.iter().enumerate() {
                let option =
                    format_with(|f| FormatOptionArgument(Separator::Soft).fmt_fields(item, f));
                if i == 0 {
                    conditional_group(&option, tag::Condition::if_group_breaks(args_id)).fmt(f)?;
                } else {
                    group(&option).fmt(f)?;
                }
            }
            return Ok(());
        }
        head.fmt(f)?;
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

/// The indent created by `logical_line` also encloses any leading `if` command.
fn can_break_before_option(f: &StataFormatter) -> bool {
    f.elements()
        .iter()
        .rev()
        .take_while(|element| !matches!(element, FormatElement::Tag(Tag::StartIndent)))
        .any(|element| {
            matches!(
                element,
                FormatElement::Line(_) | FormatElement::BestFitting { .. }
            ) || element.will_break()
        })
}

/// A trailing comment or another command would also move with the option.
fn option_ends_line(node: &StmtCommand, f: &StataFormatter) -> bool {
    let tokens = f.context().tokens();
    let after = tokens.partition_point(|token| token.start() < node.end());
    let mut following = tokens[after..]
        .iter()
        .map(Token::kind)
        .filter(|kind| *kind != K::Whitespace);
    // Reflow can pull a terminator up from the next physical line.
    if f.context().delimiter == Delimiter::Semicolon
        && following.find(|kind| *kind != K::NonLogicalNewline) != Some(K::Semicolon)
    {
        return false;
    }
    matches!(
        following.next(),
        None | Some(K::Newline | K::NonLogicalNewline | K::EndOfFile)
    )
}

/// The formatted command and indentation are common to both layouts. Compare
/// only the inline gap and option with the cost of the continuation.
fn keep_inline(option: &[FormatElement], delimiter: Delimiter) -> bool {
    let width = option.iter().try_fold(0_u32, |width, element| {
        let extra = match element {
            FormatElement::Space => 1,
            FormatElement::SourceCodeSlice { text_width, .. } => text_width.width()?.value(),
            _ => return None,
        };
        width.checked_add(extra)
    });
    let (terminator, marker) = match delimiter {
        Delimiter::Cr => (0, 4),        // " ///" stays on the first line.
        Delimiter::Semicolon => (1, 0), // The semicolon moves with the option.
    };
    width.is_some_and(|width| width.saturating_add(terminator) <= marker + 4)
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
        } else if token.kind() == K::Name
            && &source[token.range()] == "if"
            && let Some(expr @ Expr::BinOp(binary)) = &node.qualifier
            && matches!(binary.op, Operator::And | Operator::Or)
            && !f.context().preserve_line_breaks
            && f.context()
                .significant(TextRange::new(token.end(), args.end()))
                .next()
                .is_some_and(|next| next.start() == expr.start())
        {
            qualifier(token.range(), expr, f)?;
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

/// Prefer the entire qualifier on one line. Otherwise group each logical
/// operator with its operand so the next continuation marker counts toward
/// the current line's width. Parenthesized subexpressions stay together.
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
            group(&format_with(|f| {
                punctuation(Separator::Soft, f)?;
                FormatExpr(Separator::Space).fmt_fields(term, f)
            }))
            .fmt(f)?;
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
