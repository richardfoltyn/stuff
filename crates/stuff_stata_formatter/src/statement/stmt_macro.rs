use crate::{
    FormatNodeRule, StataFormatter,
    builders::{Separator, piece, punctuation},
    expression::FormatExpr,
};
use ruff_formatter::FormatResult;
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::StmtMacro;

pub(super) struct FormatStmtMacro;
impl FormatNodeRule<StmtMacro> for FormatStmtMacro {
    fn fmt_fields(&self, node: &StmtMacro, f: &mut StataFormatter) -> FormatResult<()> {
        let Some(expr) = &node.expression else {
            // Literal macro values and extended macro functions can observe spaces.
            return piece(node.range, Separator::Keep, f);
        };
        piece(
            TextRange::new(node.start(), node.keyword.end()),
            Separator::Keep,
            f,
        )?;
        piece(node.name, Separator::Space, f)?;
        punctuation(Separator::Space, f)?;
        FormatExpr(Separator::Space).fmt_fields(expr, f)
    }
}
