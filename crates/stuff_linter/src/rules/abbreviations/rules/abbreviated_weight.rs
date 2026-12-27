use crate::{
    AlwaysFixableViolation, ViolationMetadata, checkers::ast::LintContext, registry::Rule,
};
use ruff_text_size::TextRange;

struct AbbreviatedWeight<'a> {
    abbreviation: &'a str,
    target: &'a str,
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
pub(crate) fn abbreviated_weight(
    context: &mut LintContext,
    range: TextRange,
    target: &str,
    declaration: bool,
) {
    let violation = AbbreviatedWeight {
        abbreviation: &context.source[range],
        target,
    };
    super::report(
        context,
        violation,
        range,
        target,
        stuff_stata_semantic::NameKind::Weight { declaration },
    );
}
