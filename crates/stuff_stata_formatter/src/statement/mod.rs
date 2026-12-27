mod stmt_block;
mod stmt_program;
pub(crate) mod suite;

use crate::{FormatNodeRule, StataFormatter, verbatim::verbatim};
use ruff_formatter::FormatResult;
use ruff_text_size::Ranged;
use stuff_stata_ast::Stmt;

struct FormatStmt;

impl FormatNodeRule<Stmt> for FormatStmt {
    fn fmt_fields(&self, node: &Stmt, f: &mut StataFormatter) -> FormatResult<()> {
        match node {
            Stmt::Block(block) => stmt_block::FormatStmtBlock.fmt_fields(block, f),
            Stmt::Program(program) => stmt_program::FormatStmtProgram.fmt_fields(program, f),
            Stmt::Protected(_)
            | Stmt::Command(_)
            | Stmt::If(_)
            | Stmt::Macro(_)
            | Stmt::Directive(_) => {
                verbatim(node.range(), f);
                Ok(())
            }
        }
    }
}
