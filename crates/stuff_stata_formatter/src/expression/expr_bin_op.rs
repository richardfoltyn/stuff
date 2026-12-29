use super::{FormatExpr, FormatNodeRule, Separator, StataFormatter, punctuation};
use ruff_formatter::prelude::*;
use stuff_stata_ast::{Expr, ExprBinOp, Operator};

pub(super) struct FormatExprBinOp;

impl FormatNodeRule<ExprBinOp> for FormatExprBinOp {
    fn fmt_fields(&self, node: &ExprBinOp, f: &mut StataFormatter) -> FormatResult<()> {
        if node.op == Operator::Add
            && matches!(node.left.as_ref(), Expr::BinOp(left) if left.op == Operator::Add)
        {
            return additions(node, f);
        }
        group(&format_with(|f| {
            FormatExpr(Separator::Keep).fmt_fields(&node.left, f)?;
            // A leading '*' can start a comment. Break after multiplication.
            let (before, after) = if node.op == Operator::Mult {
                (Separator::Space, Separator::Soft)
            } else {
                (Separator::Soft, Separator::Space)
            };
            punctuation(before, f)?;
            FormatExpr(after).fmt_fields(&node.right, f)
        }))
        .fmt(f)
    }
}

/// Flatten only the left spine of consecutive additions. Each separator
/// consumes the original operator so comments and macro joins stay intact.
fn additions(node: &ExprBinOp, f: &mut StataFormatter) -> FormatResult<()> {
    let mut terms = vec![node.right.as_ref()];
    let mut first = node.left.as_ref();
    while let Expr::BinOp(left) = first
        && left.op == Operator::Add
    {
        terms.push(&left.right);
        first = &left.left;
    }

    let mut fill = f.fill();
    fill.entry(
        &Separator::Keep,
        &format_with(|f| FormatExpr(Separator::Keep).fmt_fields(first, f)),
    );
    for term in terms.into_iter().rev() {
        fill.entry(
            &format_with(|f| punctuation(Separator::Soft, f)),
            &format_with(|f| FormatExpr(Separator::Space).fmt_fields(term, f)),
        );
    }
    fill.finish()
}
