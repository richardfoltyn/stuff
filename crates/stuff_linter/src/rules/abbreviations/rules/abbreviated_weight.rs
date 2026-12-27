use crate::{
    AlwaysFixableViolation, ViolationMetadata, checkers::ast::LintContext, registry::Rule,
};
use ruff_diagnostics::{Edit, Fix};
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
            diagnostic.set_fix(Fix::safe_edit(Edit::range_replacement(
                target.to_owned(),
                range,
            )));
        }
    }
}
