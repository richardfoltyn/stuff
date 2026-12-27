use crate::{
    Violation, message::Diagnostic, registry::Rule, rules::abbreviations, settings::LinterSettings,
};
use ruff_text_size::{Ranged, TextRange, TextSize};
use std::collections::HashSet;
use stuff_stata_ast::{
    ModModule, Stmt,
    token::{TokenKind, Tokens},
    visitor::{Visitor, walk_stmt},
};

struct LocalPrograms<'a> {
    source: &'a str,
    names: HashSet<&'a str>,
}

impl<'a> Visitor<'a> for LocalPrograms<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::Program(program) = stmt {
            let name = &self.source[program.name];
            self.names.insert(name);
            // Stata's regression wrappers forward the original arguments to regress.
            if name == "regress" {
                self.names.extend(["reg", "regr", "regre", "regres"]);
            }
        }
        walk_stmt(self, stmt);
    }

    fn visit_expr(&mut self, _expr: &'a stuff_stata_ast::Expr) {}
}

/// A later read of stored command text can observe even a spelling-only edit.
/// Inspect significant tokens so comments and continuations between the
/// parentheses don't hide a read. Macro expansions may be inside one token.
fn last_cmdline_read(source: &str, tokens: &Tokens) -> Option<TextSize> {
    if !source.contains("cmdline") {
        return None;
    }
    let mut previous = tokens
        .iter()
        .rev()
        .filter(|token| !token.kind().is_trivia());
    while let Some(token) = previous.next() {
        let text = &source[token.range()];
        match token.kind() {
            TokenKind::Name if text == "cmdline" => {
                let mut before = previous.clone();
                if let (Some(paren), Some(class)) = (before.next(), before.next())
                    && paren.kind() == TokenKind::Lpar
                    && matches!(&source[class.range()], "e" | "r")
                {
                    return Some(class.start());
                }
            }
            TokenKind::String
            | TokenKind::LocalMacro
            | TokenKind::GlobalMacro
            | TokenKind::Protected
                if text.contains("cmdline")
                    && (text.contains('`') || token.kind() == TokenKind::Protected)
                    && (text.contains("e(") || text.contains("r(")) =>
            {
                return Some(token.start());
            }
            _ => {}
        }
    }
    None
}

pub(crate) struct LintContext<'a> {
    pub(crate) source: &'a str,
    pub(crate) rules: crate::settings::rule_table::RuleTable,
    pub(crate) diagnostics: Vec<Diagnostic>,
    local_programs: HashSet<&'a str>,
    pub(crate) last_cmdline_read: Option<TextSize>,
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
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::Command(command) = stmt
            && !command.weights.is_empty()
            && self.rules.enabled(Rule::AbbreviatedWeight)
            && !self.local_programs.contains(&self.source[command.name])
        {
            for weight in &command.weights {
                abbreviations::rules::abbreviated_weight(self, weight);
            }
        }
        walk_stmt(self, stmt);
    }
}

impl<'a> LintContext<'a> {
    pub(crate) fn new(
        path: &std::path::Path,
        source: &'a str,
        settings: &LinterSettings,
        module: &ModModule,
        tokens: &Tokens,
    ) -> Self {
        let rules = settings.rules_for_path(path);
        // A program body can call another program defined later in the file.
        let mut programs = LocalPrograms {
            source,
            names: HashSet::new(),
        };
        programs.visit_body(&module.body);
        Self {
            source,
            rules,
            diagnostics: Vec::new(),
            local_programs: programs.names,
            last_cmdline_read: last_cmdline_read(source, tokens),
        }
    }
}
