use crate::{
    AlwaysFixableViolation, ViolationMetadata, checkers::ast::LintContext, registry::Rule,
};
use ruff_text_size::TextRange;

struct AbbreviatedCommand<'a> {
    kind: &'static str,
    abbreviation: &'a str,
    target: &'a str,
}

impl ViolationMetadata for AbbreviatedCommand<'_> {
    fn rule() -> Rule {
        Rule::AbbreviatedCommand
    }
}

impl AlwaysFixableViolation for AbbreviatedCommand<'_> {
    fn message(&self) -> String {
        format!(
            "Use `{}` instead of abbreviated {} `{}`",
            self.target, self.kind, self.abbreviation
        )
    }

    fn fix_title(&self) -> String {
        format!("Replace `{}` with `{}`", self.abbreviation, self.target)
    }
}

/// ABR001
pub(crate) fn abbreviated_command(
    context: &mut LintContext,
    range: TextRange,
    target: &str,
    kind: stuff_stata_semantic::NameKind,
) {
    use stuff_stata_semantic::NameKind;
    let label = match kind {
        NameKind::Prefix => "prefix",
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
