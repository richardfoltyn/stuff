use super::{FormatExpr, FormatNodeRule, Separator, StataFormatter, punctuation};
use ruff_formatter::FormatResult;
use stuff_stata_ast::ExprSubscript;

pub(super) struct FormatExprSubscript;

impl FormatNodeRule<ExprSubscript> for FormatExprSubscript {
    fn fmt_fields(&self, node: &ExprSubscript, f: &mut StataFormatter) -> FormatResult<()> {
        FormatExpr(Separator::Keep).fmt_fields(&node.value, f)?;
        punctuation(Separator::Tight, f)?;
        FormatExpr(Separator::Tight).fmt_fields(&node.slice, f)?;
        if let Some(column) = &node.column {
            punctuation(Separator::Tight, f)?;
            FormatExpr(Separator::Space).fmt_fields(column, f)?;
        }
        punctuation(Separator::Tight, f)
    }
}
