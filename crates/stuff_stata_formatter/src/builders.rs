use crate::{StataFormatContext, StataFormatter, comments::between, verbatim::verbatim};
use ruff_formatter::{FormatOptions, prelude::*};
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::Delimiter;

/// A soft break in Stata must carry its own continuation marker in CR mode.
/// The marker and the break use the same group decision.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Separator {
    Keep,
    Tight,
    Space,
    Soft,
}

impl Format<StataFormatContext<'_>> for Separator {
    fn fmt(&self, f: &mut StataFormatter) -> FormatResult<()> {
        match self {
            Self::Space => space().fmt(f),
            Self::Soft => {
                // Only record a break when the printer chooses the expanded layout.
                if_group_breaks(&source_position(f.context().line_end)).fmt(f)?;
                if f.context().delimiter == Delimiter::Cr {
                    if_group_breaks(&token(" ///")).fmt(f)?;
                }
                if f.context().newline == "\r\n" {
                    if_group_breaks(&CarriageReturn).fmt(f)?;
                }
                soft_line_break_or_space().fmt(f)
            }
            Self::Keep | Self::Tight => Ok(()),
        }
    }
}

/// Keep the leading break and the entire item in one group. After an earlier
/// break Ruff can fit this item against the current line, including the next
/// continuation marker and any closing punctuation.
pub(crate) fn continuation<'a>(
    f: &mut StataFormatter<'a, '_, '_>,
    fields: impl Fn(Separator, &mut StataFormatter<'a, '_, '_>) -> FormatResult<()>,
) -> FormatResult<()> {
    group(&format_with(|f| fields(Separator::Soft, f))).fmt(f)
}

/// Keep Ruff in LF mode so it does not translate newlines inside protected slices.
pub(crate) struct CarriageReturn;

impl Format<StataFormatContext<'_>> for CarriageReturn {
    fn fmt(&self, f: &mut StataFormatter) -> FormatResult<()> {
        f.write_element(FormatElement::Text {
            text: "\r".into(),
            text_width: TextWidth::from_text("\r", f.options().indent_width()),
        });
        Ok(())
    }
}

/// Emit a node or token without reconstructing its spelling. Node rules own
/// only the gap on the left. Comments and macro joins take precedence.
pub(crate) fn piece(
    range: TextRange,
    separator: Separator,
    f: &mut StataFormatter,
) -> FormatResult<()> {
    let gap = TextRange::new(f.context().cursor, range.start());
    between(gap, separator, f)?;
    verbatim(range, f);
    f.context_mut().cursor = range.end();
    Ok(())
}

pub(crate) fn punctuation(separator: Separator, f: &mut StataFormatter) -> FormatResult<()> {
    let token = f
        .context()
        .next()
        .expect("punctuation in checked expression");
    piece(token.range(), separator, f)
}
