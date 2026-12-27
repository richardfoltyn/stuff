use crate::{
    Violation, message::Diagnostic, registry::Rule, rules::abbreviations, settings::LinterSettings,
};
use ruff_text_size::TextRange;
use stuff_stata_ast::{Weight, visitor::Visitor};

pub(crate) struct LintContext<'a> {
    pub(crate) source: &'a str,
    pub(crate) rules: crate::settings::rule_table::RuleTable,
    pub(crate) diagnostics: Vec<Diagnostic>,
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

impl<'a> Visitor<'a> for LintContext<'_> {
    fn visit_weight(&mut self, weight: &'a Weight) {
        if self.rules.enabled(Rule::AbbreviatedWeight) {
            abbreviations::rules::abbreviated_weight(self, weight);
        }
        if let Some(expression) = &weight.expression {
            self.visit_expr(expression);
        }
    }
}

impl<'a> LintContext<'a> {
    pub(crate) fn new(path: &std::path::Path, source: &'a str, settings: &LinterSettings) -> Self {
        let mut rules = settings.rules.clone();
        for ignore in &settings.per_file_ignores {
            if ignore.pattern.is_match(path) != ignore.negated {
                for &rule in &ignore.rules {
                    rules.disable(rule);
                }
            }
        }
        Self {
            source,
            rules,
            diagnostics: Vec::new(),
        }
    }
}
