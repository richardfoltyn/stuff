use crate::{
    AlwaysFixableViolation, ViolationMetadata, checkers::ast::LintContext, registry::Rule,
};
use ruff_diagnostics::{Edit, Fix};
use ruff_text_size::{Ranged, TextRange, TextSize};
use stuff_stata_ast::token::{TokenKind, Tokens};

pub(crate) struct StarComment;

impl ViolationMetadata for StarComment {
    const MESSAGE_FORMATS: &'static [&'static str] = &["Use `//` instead of a leading `*` comment"];

    fn rule() -> Rule {
        Rule::StarComment
    }
}

impl AlwaysFixableViolation for StarComment {
    fn message(&self) -> String {
        Self::MESSAGE_FORMATS[0].to_owned()
    }

    fn fix_title(&self) -> String {
        "Replace `*` with `//`".to_owned()
    }
}

/// A star ends at a logical boundary. Slashes always consume one physical
/// line, including any semicolon or executable code following the comment.
pub(crate) fn star_comments<'a>(
    tokens: &'a Tokens,
    source: &'a str,
) -> impl Iterator<Item = (TextRange, &'static str)> + 'a {
    let mut newline_mode = true;
    let mut standalone = true;
    tokens.iter().filter_map(move |token| {
        let text = &source[token.range()];
        match token.kind() {
            TokenKind::Directive => newline_mode = text.trim_end_matches(';').ends_with("cr"),
            TokenKind::Newline => standalone = true,
            TokenKind::Whitespace | TokenKind::Bom => {}
            TokenKind::StarComment if newline_mode && standalone => {
                let body = &text[1..];
                if !body.starts_with('!')
                    && !body.contains(['\n', '\r'])
                    && !stuff_stata_index::is_section_fence(text)
                    && stuff_stata_index::format_directive(body).is_none()
                {
                    let marker = if body.is_empty() || body.starts_with(char::is_whitespace) {
                        "//"
                    } else {
                        "// "
                    };
                    return Some((token.range(), marker));
                }
            }
            _ => standalone = false,
        }
        None
    })
}

/// C001
pub(crate) fn star_comment(context: &mut LintContext, tokens: &Tokens) {
    for (comment, marker) in star_comments(tokens, context.source) {
        let range = TextRange::at(comment.start(), TextSize::new(1));
        context
            .report_diagnostic(StarComment, range)
            .set_fix(Fix::safe_edit(Edit::range_replacement(
                marker.to_owned(),
                range,
            )));
    }
}
