use crate::checkers::ast::LintContext;
use ruff_text_size::TextRange;

pub(crate) struct AbbreviatedCommand<'a> {
    kind: &'static str,
    abbreviation: &'a str,
    target: &'a str,
}

abbreviation!(
    AbbreviatedCommand,
    "Use `{target}` instead of abbreviated {kind} `{abbreviation}`",
    kind,
    target,
    abbreviation
);

/// ABR001
pub(crate) fn abbreviated_command(
    context: &mut LintContext,
    range: TextRange,
    target: &str,
    kind: stuff_stata_semantic::NameKind,
) {
    use stuff_stata_semantic::NameKind;
    let label = match kind {
        NameKind::Prefix { .. } => "prefix",
        NameKind::Subcommand => "subcommand",
        _ => "command",
    };
    let violation = AbbreviatedCommand {
        kind: label,
        abbreviation: &context.source[range],
        target,
    };
    super::report(context, violation, range, target, kind);
}
