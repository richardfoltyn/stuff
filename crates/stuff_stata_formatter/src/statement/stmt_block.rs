use crate::{FormatNodeRule, StataFormatter};
use ruff_formatter::FormatResult;
use stuff_stata_ast::StmtBlock;

pub(super) struct FormatStmtBlock;

impl FormatNodeRule<StmtBlock> for FormatStmtBlock {
    fn fmt_fields(&self, node: &StmtBlock, f: &mut StataFormatter) -> FormatResult<()> {
        super::suite::block(node.header, &node.body, node.end.expect("checked parse"), f)
    }
}
