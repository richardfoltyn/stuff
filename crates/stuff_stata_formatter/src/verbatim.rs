use crate::StataFormatter;
use ruff_formatter::{FormatContext, FormatOptions, prelude::*};
use ruff_text_size::TextRange;

/// Preserve original terminators even in a mixed-ending file. Ruff's slice
/// builder only accepts LF. Emit its underlying element with literal CR bytes
/// and leave the printer in LF mode so it never translates a source newline.
/// For CR-only files, use Ruff's native CR output and LF internally instead.
pub(crate) fn verbatim(range: TextRange, f: &mut StataFormatter) {
    if !range.is_empty() {
        let raw = &f.context().source()[range];
        if f.context().newline == "\r" && raw.contains('\r') {
            f.write_element(FormatElement::Text {
                text: raw.replace('\r', "\n").into_boxed_str(),
                text_width: TextWidth::Multiline,
            });
            return;
        }
        let slice = f.context().source_code().slice(range);
        let text_width = TextWidth::from_text(raw, f.options().indent_width());
        f.write_element(FormatElement::SourceCodeSlice { slice, text_width });
    }
}
