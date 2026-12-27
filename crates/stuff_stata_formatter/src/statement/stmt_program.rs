use crate::{FormatNodeRule, StataFormatter};
use ruff_formatter::FormatResult;
use stuff_stata_ast::StmtProgram;

pub(super) struct FormatStmtProgram;

impl FormatNodeRule<StmtProgram> for FormatStmtProgram {
    fn fmt_fields(&self, node: &StmtProgram, f: &mut StataFormatter) -> FormatResult<()> {
        super::suite::block(node.header, &node.body, node.end.expect("checked parse"), f)
    }
}
