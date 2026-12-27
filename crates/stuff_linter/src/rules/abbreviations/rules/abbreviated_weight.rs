use crate::checkers::ast::LintContext;
use ruff_text_size::TextRange;

pub(crate) struct AbbreviatedWeight<'a> {
    abbreviation: &'a str,
    target: &'a str,
}

abbreviation!(
    AbbreviatedWeight,
    "Use `{target}` instead of abbreviated weight type `{abbreviation}`",
    target,
    abbreviation
);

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
