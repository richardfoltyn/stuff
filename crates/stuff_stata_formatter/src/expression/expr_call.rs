use super::{
    FormatExpr, FormatExprContinuation, FormatNodeRule, Separator, StataFormatter, punctuation,
};
use ruff_formatter::prelude::*;
use stuff_stata_ast::ExprCall;

pub(super) struct FormatExprCall;

impl FormatNodeRule<ExprCall> for FormatExprCall {
    fn fmt_fields(&self, node: &ExprCall, f: &mut StataFormatter) -> FormatResult<()> {
        FormatExpr(Separator::Keep).fmt_fields(&node.func, f)?;
        punctuation(Separator::Tight, f)?;
        group(&format_with(|f| {
            if let Some((first, rest)) = node.arguments.split_first() {
                FormatExpr(Separator::Tight).fmt_fields(first, f)?;
                for arg in rest {
                    FormatExprContinuation::AfterPunctuation(Separator::Tight)
                        .fmt_fields(arg, f)?;
                }
            }
            punctuation(Separator::Tight, f)
        }))
        .fmt(f)
    }
}
