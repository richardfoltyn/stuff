use super::{FormatExpr, FormatNodeRule, Separator, StataFormatter, between, punctuation};
use ruff_formatter::prelude::*;
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::{Expr, ExprBinOp, Operator};

pub(super) struct FormatExprBinOp;

impl FormatNodeRule<ExprBinOp> for FormatExprBinOp {
    fn fmt_fields(&self, node: &ExprBinOp, f: &mut StataFormatter) -> FormatResult<()> {
        if let Expr::BinOp(left) = node.left.as_ref()
            && same_chain(left.op, node.op)
        {
            return chain(node, f);
        }
        group(&format_with(|f| {
            FormatExpr(Separator::Keep).fmt_fields(&node.left, f)?;
            let (before, after) = separators(node.op);
            punctuation(before, f)?;
            FormatExpr(after).fmt_fields(&node.right, f)
        }))
        .fmt(f)
    }
}

fn same_chain(left: Operator, right: Operator) -> bool {
    use Operator::{Add, And, Div, Mult, Or, Sub};
    matches!(
        (left, right),
        (And, And) | (Or, Or) | (Add | Sub, Add | Sub) | (Mult | Div, Mult | Div)
    )
}

fn separators(op: Operator) -> (Separator, Separator) {
    // A leading '*' can start a comment. Break after multiplication.
    if op == Operator::Mult {
        (Separator::Space, Separator::Soft)
    } else {
        (Separator::Soft, Separator::Space)
    }
}

/// Follow only left children at the same precedence. Each right operand
/// remains a complete subtree, including any explicit parentheses.
fn chain(node: &ExprBinOp, f: &mut StataFormatter) -> FormatResult<()> {
    let mut terms = vec![node];
    let mut first = node.left.as_ref();
    while let Expr::BinOp(left) = first
        && same_chain(left.op, node.op)
    {
        terms.push(left);
        first = &left.left;
    }

    let mut fill = f.fill();
    fill.entry(
        &Separator::Keep,
        &format_with(|f| FormatExpr(Separator::Keep).fmt_fields(first, f)),
    );
    for term in terms.into_iter().rev() {
        let (before, after) = separators(term.op);
        fill.entry(
            &format_with(|f| {
                // Both gaps belong to the fill separator so its break can
                // occur on either side of the original operator.
                punctuation(before, f)?;
                let gap = TextRange::new(f.context().cursor, term.right.start());
                between(gap, after, f)?;
                f.context_mut().cursor = gap.end();
                Ok(())
            }),
            &format_with(|f| FormatExpr(Separator::Keep).fmt_fields(&term.right, f)),
        );
    }
    fill.finish()
}
