use crate::{
    FormatNodeRule, StataFormatter,
    builders::{Separator, piece, punctuation},
    expression::FormatExpr,
};
use ruff_formatter::FormatResult;
use ruff_text_size::Ranged;
use stuff_stata_ast::{Plot, token::TokenKind as K};

pub(crate) struct FormatPlot;
impl FormatNodeRule<Plot> for FormatPlot {
    fn fmt_fields(&self, node: &Plot, f: &mut StataFormatter) -> FormatResult<()> {
        punctuation(Separator::Soft, f)?;
        piece(node.name, Separator::Tight, f)?;
        for token in f.context().significant(node.range) {
            if token.start() < f.context().cursor {
                continue;
            }
            if token.kind() == K::Rpar {
                break;
            }
            if token.kind() == K::Comma {
                punctuation(Separator::Tight, f)?;
                super::option_argument::options(&node.options, Separator::Space, f)?;
            } else if let Some(expr) = &node.expression
                && token.start() == expr.start()
            {
                FormatExpr(Separator::Space).fmt_fields(expr, f)?;
            } else {
                piece(token.range(), Separator::Space, f)?;
            }
        }
        punctuation(Separator::Tight, f)
    }
}
