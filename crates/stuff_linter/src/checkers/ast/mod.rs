use crate::{
    Violation, message::Diagnostic, registry::Rule, rules::abbreviations, settings::LinterSettings,
};
use ruff_text_size::{Ranged, TextRange, TextSize};
use stuff_stata_ast::{
    ModModule, Stmt,
    token::{Token, TokenKind, Tokens},
};
use stuff_stata_semantic::{NameKind, SemanticModel};

/// Stata accepts both e(cmdline) and e(cmd/* comment */line). The lossless
/// token stream keeps the individual fragments on either side of the comment.
fn has_cmdline_argument(source: &str, tail: &[Token]) -> bool {
    let mut parts = tail.iter().filter(|token| !token.kind().is_trivia());
    if parts.next().map(Token::kind) != Some(TokenKind::Lpar) {
        return false;
    }
    let mut remaining = "cmdline";
    for token in parts {
        if remaining.is_empty() {
            return token.kind() == TokenKind::Rpar;
        }
        let Some(rest) = remaining.strip_prefix(&source[token.range()]) else {
            return false;
        };
        remaining = rest;
    }
    false
}

/// A later read of stored command text can observe even a spelling-only edit.
/// Macro expansions may be inside one token.
fn last_cmdline_read(source: &str, tokens: &Tokens) -> Option<TextSize> {
    if !source.contains("cmdline") && !source.contains("/*") {
        return None;
    }
    for (index, token) in tokens.iter().enumerate().rev() {
        let text = &source[token.range()];
        match token.kind() {
            TokenKind::Name
                if matches!(text, "e" | "r")
                    && has_cmdline_argument(source, &tokens[index + 1..]) =>
            {
                return Some(token.start());
            }
            // Stata removes comments inside a bare macro reference before
            // expansion. Keep possible split stored-result names conservative.
            TokenKind::LocalMacro
                if text.contains("/*") && (text.contains("`e") || text.contains("`r")) =>
            {
                return Some(token.start());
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
    // A program body or loop can execute after a call written further down
    // the file. Source order alone cannot bound the lifetime of those reads.
    if context.last_cmdline_read.is_some()
        && module
            .body
            .iter()
            .any(|stmt| matches!(stmt, Stmt::Program(_) | Stmt::Block(_)))
    {
        context.last_cmdline_read = Some(module.end());
    }
    let model = SemanticModel::new(module, tokens, context.source);
    model.resolve_names(module, |kind, range, target| {
        if &context.source[range] == target {
            return;
        }
        match kind {
            NameKind::Command | NameKind::Prefix | NameKind::Subcommand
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
    pub(crate) fn new(
        path: &std::path::Path,
        source: &'a str,
        settings: &LinterSettings,
        tokens: &Tokens,
    ) -> Self {
        let rules = settings.rules_for_path(path);
        Self {
            source,
            rules,
            diagnostics: Vec::new(),
            last_cmdline_read: last_cmdline_read(source, tokens),
        }
    }
}
