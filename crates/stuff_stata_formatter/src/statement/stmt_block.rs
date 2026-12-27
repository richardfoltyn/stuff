use crate::{
    FormatNodeRule, StataFormatter,
    builders::{Separator, piece},
    expression::FormatExpr,
};
use ruff_formatter::prelude::*;
use ruff_text_size::Ranged;
use stuff_stata_ast::{BlockKind, StmtBlock, token::TokenKind as K};

pub(super) struct FormatStmtBlock;

impl FormatNodeRule<StmtBlock> for FormatStmtBlock {
    fn fmt_fields(&self, node: &StmtBlock, f: &mut StataFormatter) -> FormatResult<()> {
        if !f.context().source()[node.header].ends_with('{') {
            // Never promote a possibly ignored opening-line tail to code.
            piece(node.header, Separator::Keep, f)?;
            return super::suite::block(&node.body, node.end.expect("checked block"), f);
        }
        let header = format_with(|f: &mut StataFormatter| {
            let mut after_equal = false;
            for token in f.context().significant(node.header) {
                if token.start() < f.context().cursor {
                    continue;
                }
                if let Some(expr) = &node.condition
                    && expr.start() == token.start()
                {
                    FormatExpr(Separator::Space).fmt_fields(expr, f)?;
                    continue;
                }
                let separator =
                    if token.start() == node.start() || token.start() < node.keyword.start() {
                        Separator::Keep
                    } else if token.end() == node.header.end()
                        || token.start() == node.keyword.start()
                        || node.condition.is_some()
                        || node.kind == BlockKind::Forvalues
                            && (after_equal
                                || token.kind() == K::Equal
                                || f.context().cursor == node.keyword.end())
                    {
                        Separator::Space
                    } else {
                        Separator::Keep
                    };
                piece(token.range(), separator, f)?;
                after_equal = token.kind() == K::Equal;
            }
            Ok(())
        });
        super::logical_line(node.header, header, f)?;
        super::suite::block(&node.body, node.end.expect("checked block"), f)
    }
}
