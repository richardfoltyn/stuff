use crate::{
    FormatNodeRule, StataFormatter,
    builders::{Separator, piece},
    comments::between,
};
use ruff_formatter::prelude::*;
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::{OptionArgument, token::TokenKind as K};

pub(crate) struct FormatOptionArgument(pub(crate) Separator);

impl FormatNodeRule<OptionArgument> for FormatOptionArgument {
    fn fmt_fields(&self, node: &OptionArgument, f: &mut StataFormatter) -> FormatResult<()> {
        piece(node.name, self.0, f)?;
        if let Some(range) = node.argument {
            // Arbitrary strings and nested option grammars can capture their
            // original text. Only trim the edges of simple static arguments.
            let tokens = f.context().significant(range);
            if tokens
                .clone()
                .all(|t| matches!(t.kind(), K::Name | K::Number | K::Lpar | K::Rpar))
            {
                let mut previous = None;
                for token in tokens {
                    let sep = if previous.is_none()
                        || previous == Some(K::Lpar)
                        || token.kind() == K::Rpar
                    {
                        Separator::Tight
                    } else {
                        Separator::Keep
                    };
                    piece(token.range(), sep, f)?;
                    previous = Some(token.kind());
                }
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
