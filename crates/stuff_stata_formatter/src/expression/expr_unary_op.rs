use super::{FormatExpr, FormatNodeRule, Separator, StataFormatter, punctuation};
use ruff_formatter::FormatResult;
use stuff_stata_ast::ExprUnaryOp;

pub(super) struct FormatExprUnaryOp;

impl FormatNodeRule<ExprUnaryOp> for FormatExprUnaryOp {
    fn fmt_fields(&self, node: &ExprUnaryOp, f: &mut StataFormatter) -> FormatResult<()> {
        punctuation(Separator::Keep, f)?;
        FormatExpr(Separator::Tight).fmt_fields(&node.operand, f)
    }
}
