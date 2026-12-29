use super::{FormatExpr, FormatNodeRule, Separator, StataFormatter, punctuation};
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
                    punctuation(Separator::Tight, f)?;
                    // Measure the break with its argument. The printer also sees
                    // the following comma and continuation marker or closing ')'.
                    group(&format_with(|f| {
                        FormatExpr(Separator::Soft).fmt_fields(arg, f)
                    }))
                    .fmt(f)?;
                }
            }
            punctuation(Separator::Tight, f)
        }))
        .fmt(f)
    }
}
