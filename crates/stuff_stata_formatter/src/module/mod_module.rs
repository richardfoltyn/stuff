use crate::{FormatNodeRule, StataFormatContext, StataFormatter, statement::suite::FormatSuite};
use ruff_formatter::{FormatResult, FormatRule};
use stuff_stata_ast::ModModule;

pub(crate) struct FormatModModule;

impl FormatRule<ModModule, StataFormatContext<'_>> for FormatModModule {
    fn fmt(&self, node: &ModModule, f: &mut StataFormatter) -> FormatResult<()> {
        self.fmt_fields(node, f)
    }
}

impl FormatNodeRule<ModModule> for FormatModModule {
    fn fmt_fields(&self, node: &ModModule, f: &mut StataFormatter) -> FormatResult<()> {
        FormatSuite(node.range).fmt(&node.body, f)
    }
}
