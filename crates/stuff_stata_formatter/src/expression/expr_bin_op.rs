use super::{FormatExpr, FormatNodeRule, Separator, StataFormatter, punctuation};
use ruff_formatter::prelude::*;
use stuff_stata_ast::{ExprBinOp, Operator};

pub(super) struct FormatExprBinOp;

impl FormatNodeRule<ExprBinOp> for FormatExprBinOp {
    fn fmt_fields(&self, node: &ExprBinOp, f: &mut StataFormatter) -> FormatResult<()> {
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
