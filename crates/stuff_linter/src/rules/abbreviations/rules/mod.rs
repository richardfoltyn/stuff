mod abbreviated_command;
mod abbreviated_option;
mod abbreviated_weight;

pub(crate) use abbreviated_command::abbreviated_command;
pub(crate) use abbreviated_option::abbreviated_option;
pub(crate) use abbreviated_weight::abbreviated_weight;

use crate::{Violation, checkers::ast::LintContext};
use ruff_diagnostics::{Applicability, Edit, Fix};
use ruff_text_size::TextRange;

fn report(
    context: &mut LintContext,
    violation: impl Violation,
    range: TextRange,
    target: &str,
    kind: stuff_stata_semantic::NameKind,
) {
    let applicability = if context.reads.observes_spelling(range.end(), kind, target) {
        Applicability::Unsafe
    } else {
        Applicability::Safe
    };
    let edit = Edit::range_replacement(target.to_owned(), range);
    context
        .report_diagnostic(violation, range)
        .set_fix(Fix::applicable_edit(edit, applicability));
}
