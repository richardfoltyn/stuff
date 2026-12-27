// Use each format string for both the diagnostic and the rule catalogue.
// Named arguments are checked by format! at compile time.
macro_rules! abbreviation {
    ($name:ident, $message:literal, $($field:ident),+) => {
        impl crate::ViolationMetadata for $name<'_> {
            const MESSAGE_FORMATS: &'static [&'static str] = &[$message];

            fn rule() -> crate::registry::Rule {
                crate::registry::Rule::$name
            }
        }

        impl crate::AlwaysFixableViolation for $name<'_> {
            fn message(&self) -> String {
                format!($message, $($field = self.$field),+)
            }

            fn fix_title(&self) -> String {
                format!("Replace `{}` with `{}`", self.abbreviation, self.target)
            }
        }
    };
}

mod abbreviated_command;
mod abbreviated_option;
mod abbreviated_weight;

pub(crate) use abbreviated_command::{AbbreviatedCommand, abbreviated_command};
pub(crate) use abbreviated_option::{AbbreviatedOption, abbreviated_option};
pub(crate) use abbreviated_weight::{AbbreviatedWeight, abbreviated_weight};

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
