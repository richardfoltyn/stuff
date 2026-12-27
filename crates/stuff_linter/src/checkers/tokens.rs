use super::ast::LintContext;
use crate::{registry::Rule, rules::comments};
use stuff_stata_ast::token::Tokens;

pub(crate) fn check_tokens(tokens: &Tokens, context: &mut LintContext) {
    if context.rules.enabled(Rule::StarComment) {
        comments::rules::star_comment(context, tokens);
    }
}
