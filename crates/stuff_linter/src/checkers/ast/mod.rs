use crate::{
    Violation, message::Diagnostic, registry::Rule, rules::abbreviations, settings::LinterSettings,
};
use ruff_text_size::TextRange;
use stuff_stata_ast::{ModModule, token::Tokens};
use stuff_stata_semantic::{NameKind, SemanticModel, StoredResultReads};

pub(crate) struct LintContext<'a> {
    pub(crate) source: &'a str,
    pub(crate) rules: crate::settings::rule_table::RuleTable,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) reads: StoredResultReads,
}

impl LintContext<'_> {
    pub(crate) fn report_diagnostic<V: Violation>(
        &mut self,
        violation: V,
        range: TextRange,
    ) -> &mut Diagnostic {
        self.diagnostics.push_mut(violation.into_diagnostic(range))
    }
}

pub(crate) fn check_ast(module: &ModModule, tokens: &Tokens, context: &mut LintContext) {
    use abbreviations::rules::{abbreviated_command, abbreviated_option, abbreviated_weight};
    if ![
        Rule::AbbreviatedCommand,
        Rule::AbbreviatedOption,
        Rule::AbbreviatedWeight,
    ]
    .into_iter()
    .any(|rule| context.rules.enabled(rule))
    {
        return;
    }
    context.reads = StoredResultReads::from_tokens(module, tokens, context.source);
    let model = SemanticModel::new(module, tokens, context.source);
    model.resolve_names(module, |kind, range, target| {
        if &context.source[range] == target {
            return;
        }
        match kind {
            NameKind::Command | NameKind::Prefix { .. } | NameKind::Subcommand
                if context.rules.enabled(Rule::AbbreviatedCommand) =>
            {
                abbreviated_command(context, range, target, kind);
            }
            NameKind::Option if context.rules.enabled(Rule::AbbreviatedOption) => {
                abbreviated_option(context, range, target);
            }
            NameKind::Weight { declaration } if context.rules.enabled(Rule::AbbreviatedWeight) => {
                abbreviated_weight(context, range, target, declaration);
            }
            _ => {}
        }
    });
}

impl<'a> LintContext<'a> {
    pub(crate) fn new(path: &std::path::Path, source: &'a str, settings: &LinterSettings) -> Self {
        let rules = settings.rules_for_path(path);
        Self {
            source,
            rules,
            diagnostics: Vec::new(),
            reads: StoredResultReads::default(),
        }
    }
}
