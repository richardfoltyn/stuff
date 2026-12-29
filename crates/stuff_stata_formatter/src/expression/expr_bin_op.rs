use super::{FormatExpr, FormatExprContinuation, FormatNodeRule, Separator, StataFormatter};
use ruff_formatter::FormatResult;
use stuff_stata_ast::{ExprBinOp, Operator};

pub(super) struct FormatExprBinOp;

impl FormatNodeRule<ExprBinOp> for FormatExprBinOp {
    fn fmt_fields(&self, node: &ExprBinOp, f: &mut StataFormatter) -> FormatResult<()> {
        // Walking the left operand first keeps successive terms in source
        // order. Each right operand stays grouped until it needs its own break.
        FormatExpr(Separator::Keep).fmt_fields(&node.left, f)?;
        let continuation = if node.op == Operator::Mult {
            // A leading '*' can start a comment.
            FormatExprContinuation::AfterPunctuation(Separator::Space)
        } else {
            FormatExprContinuation::BeforeOperator
        };
        continuation.fmt_fields(&node.right, f)
    }
}
