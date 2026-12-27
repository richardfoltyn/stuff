use crate::checkers::ast::LintContext;
use ruff_text_size::TextRange;

pub(crate) struct AbbreviatedOption<'a> {
    abbreviation: &'a str,
    target: &'a str,
}

abbreviation!(
    AbbreviatedOption,
    "Use `{target}` instead of abbreviated option `{abbreviation}`",
    target,
    abbreviation
);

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
