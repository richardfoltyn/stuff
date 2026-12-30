use crate::{
    FormatNodeRule, StataFormatter,
    builders::{Separator, piece},
    comments::between,
};
use ruff_formatter::prelude::*;
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::{
    OptionArgument,
    token::{Token, TokenKind as K},
};

/// Only the outer edges of a flat list of names and numbers can be trimmed.
/// Nested parentheses can be literal text in titles and separators.
pub(crate) fn simple_argument(tokens: &[Token]) -> Option<(TextRange, TextRange, TextRange)> {
    let [open, inner @ .., close] = tokens else {
        return None;
    };
    if open.kind() != K::Lpar || close.kind() != K::Rpar {
        return None;
    }
    let mut body: Option<TextRange> = None;
    for token in inner {
        match token.kind() {
            K::Name | K::Number => {
                body = Some(body.map_or(token.range(), |r| r.cover(token.range())));
            }
            K::Whitespace | K::NonLogicalNewline => {}
            _ => return None,
        }
    }
    Some((
        open.range(),
        body.unwrap_or(TextRange::empty(open.end())),
        close.range(),
    ))
}

pub(crate) struct FormatOptionArgument(pub(crate) Separator);

impl FormatNodeRule<OptionArgument> for FormatOptionArgument {
    fn fmt_fields(&self, node: &OptionArgument, f: &mut StataFormatter) -> FormatResult<()> {
        piece(node.name, self.0, f)?;
        if let Some(range) = node.argument {
            if let Some((open, body, close)) = simple_argument(f.context().tokens().in_range(range))
            {
                piece(open, Separator::Tight, f)?;
                piece(body, Separator::Tight, f)?;
                piece(close, Separator::Tight, f)?;
            } else {
                piece(range, Separator::Tight, f)?;
            }
        }
        Ok(())
    }
}

/// A normal option list fills as many options as will fit per continuation.
/// Separators with attached comments must stay outside the fill.
pub(crate) fn options(
    items: &[OptionArgument],
    first: Separator,
    f: &mut StataFormatter,
) -> FormatResult<()> {
    let Some(head) = items.first() else {
        return Ok(());
    };
    let source = f.context().source();
    if f.context().preserve_line_breaks
        || f.context()
            .comments
            .in_gap(head.range.cover(items.last().unwrap().range))
            .iter()
            .any(|&r| source[r].trim_end() != "///")
    {
        for (i, item) in items.iter().enumerate() {
            FormatOptionArgument(if i == 0 { first } else { Separator::Soft })
                .fmt_fields(item, f)?;
        }
        return Ok(());
    }
    between(TextRange::new(f.context().cursor, head.start()), first, f)?;
    f.context_mut().cursor = head.start();
    let mut fill = f.fill();
    for item in items {
        fill.entry(
            &Separator::Soft,
            &format_with(|f| FormatOptionArgument(Separator::Tight).fmt_fields(item, f)),
        );
    }
    fill.finish()
}
