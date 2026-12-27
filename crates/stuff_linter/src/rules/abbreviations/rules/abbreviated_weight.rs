use crate::{
    AlwaysFixableViolation, ViolationMetadata, checkers::ast::LintContext, registry::Rule,
};
use ruff_diagnostics::{Applicability, Edit, Fix};
use stuff_stata_ast::Weight;

struct AbbreviatedWeight<'a> {
    abbreviation: &'a str,
    target: &'static str,
}

impl ViolationMetadata for AbbreviatedWeight<'_> {
    fn rule() -> Rule {
        Rule::AbbreviatedWeight
    }
}

impl AlwaysFixableViolation for AbbreviatedWeight<'_> {
    fn message(&self) -> String {
        format!(
            "Use `{}` instead of abbreviated weight type `{}`",
            self.target, self.abbreviation
        )
    }

    fn fix_title(&self) -> String {
        format!("Replace `{}` with `{}`", self.abbreviation, self.target)
    }
}

/// ABR003
pub(crate) fn abbreviated_weight(context: &mut LintContext, weight: &Weight) {
    let applicability = if !weight.declaration
        && context
            .last_cmdline_read
            .is_some_and(|read| read >= weight.range.end())
    {
        Applicability::Unsafe
    } else {
        Applicability::Safe
    };
    for &range in &weight.names {
        let abbreviation = &context.source[range];
        if let Some(target) = Weight::canonical_name(abbreviation)
            && abbreviation != target
        {
            let diagnostic = context.report_diagnostic(
                AbbreviatedWeight {
                    abbreviation,
                    target,
                },
                range,
            );
            let edit = Edit::range_replacement(target.to_owned(), range);
            diagnostic.set_fix(Fix::applicable_edit(edit, applicability));
        }
    }
}
