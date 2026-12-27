use crate::{
    FormatNodeRule, StataFormatter,
    builders::{Separator, piece, punctuation},
    expression::FormatExpr,
};
use ruff_formatter::FormatResult;
use ruff_text_size::Ranged;
use stuff_stata_ast::Weight;

pub(crate) struct FormatWeight;

impl FormatNodeRule<Weight> for FormatWeight {
    fn fmt_fields(&self, node: &Weight, f: &mut StataFormatter) -> FormatResult<()> {
        if !node.declaration && f.context().reads.observes_weight(node.start()) {
            return piece(node.range, Separator::Soft, f);
        }
        punctuation(
            if node.declaration {
                Separator::Space
            } else {
                Separator::Soft
            },
            f,
        )?;
        for (i, name) in node.names.iter().enumerate() {
            piece(
                *name,
                if i == 0 {
                    Separator::Tight
                } else {
                    Separator::Space
                },
                f,
            )?;
        }
        if let Some(expr) = &node.expression {
            punctuation(Separator::Tight, f)?;
            FormatExpr(Separator::Tight).fmt_fields(expr, f)?;
        }
        // The optional slash in a syntax weight declaration stays attached.
        while f.context().cursor < node.end() {
            punctuation(Separator::Tight, f)?;
        }
        Ok(())
    }
}
