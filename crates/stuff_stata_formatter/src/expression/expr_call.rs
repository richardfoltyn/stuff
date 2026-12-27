use super::{FormatExpr, FormatNodeRule, Separator, StataFormatter, punctuation};
use ruff_formatter::prelude::*;
use stuff_stata_ast::ExprCall;

pub(super) struct FormatExprCall;

impl FormatNodeRule<ExprCall> for FormatExprCall {
    fn fmt_fields(&self, node: &ExprCall, f: &mut StataFormatter) -> FormatResult<()> {
        FormatExpr(Separator::Keep).fmt_fields(&node.func, f)?;
        punctuation(Separator::Tight, f)?;
        group(&format_with(|f| {
            for (i, arg) in node.arguments.iter().enumerate() {
                let separator = if i == 0 {
                    Separator::Tight
                } else {
                    punctuation(Separator::Tight, f)?;
                    Separator::Soft
                };
                FormatExpr(separator).fmt_fields(arg, f)?;
            }
            punctuation(Separator::Tight, f)
        }))
        .fmt(f)
    }
}
