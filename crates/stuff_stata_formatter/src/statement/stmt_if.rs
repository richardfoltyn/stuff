use crate::{
    FormatNodeRule, StataFormatter,
    builders::{Separator, piece},
    comments::between,
    expression::FormatExpr,
};
use ruff_formatter::FormatResult;
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::StmtIf;

pub(super) struct FormatStmtIf;

impl FormatNodeRule<StmtIf> for FormatStmtIf {
    fn fmt_fields(&self, node: &StmtIf, f: &mut StataFormatter) -> FormatResult<()> {
        let end = node
            .condition
            .as_ref()
            .map_or(node.body.start(), Ranged::start);
        for token in f.context().significant(TextRange::new(node.start(), end)) {
            piece(token.range(), Separator::Keep, f)?;
        }
        if let Some(expr) = &node.condition {
            FormatExpr(Separator::Space).fmt_fields(expr, f)?;
        }
        between(
            TextRange::new(f.context().cursor, node.body.start()),
            Separator::Soft,
            f,
        )?;
        f.context_mut().cursor = node.body.start();
        super::simple(&node.body, f)
    }
}
