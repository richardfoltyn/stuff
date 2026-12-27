use crate::{
    AlwaysFixableViolation, ViolationMetadata, checkers::ast::LintContext, registry::Rule,
};
use ruff_text_size::TextRange;

struct AbbreviatedOption<'a> {
    abbreviation: &'a str,
    target: &'a str,
}

impl ViolationMetadata for AbbreviatedOption<'_> {
    fn rule() -> Rule {
        Rule::AbbreviatedOption
    }
}

impl AlwaysFixableViolation for AbbreviatedOption<'_> {
    fn message(&self) -> String {
        format!(
            "Use `{}` instead of abbreviated option `{}`",
            self.target, self.abbreviation
        )
    }

    fn fix_title(&self) -> String {
        format!("Replace `{}` with `{}`", self.abbreviation, self.target)
    }
}

/// ABR002
pub(crate) fn abbreviated_option(context: &mut LintContext, range: TextRange, target: &str) {
    let violation = AbbreviatedOption {
        abbreviation: &context.source[range],
        target,
    };
    super::report(
        context,
        violation,
        range,
        target,
        stuff_stata_semantic::NameKind::Option,
    );
}
