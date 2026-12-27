use crate::StataFormatter;
use ruff_formatter::{FormatContext, FormatOptions, prelude::*};
use ruff_text_size::TextRange;

/// Preserve original terminators even in a mixed-ending file. Ruff's slice
/// builder only accepts LF. Emit its underlying element with literal CR bytes
/// and leave the printer in LF mode so it never translates a source newline.
pub(crate) fn verbatim(range: TextRange, f: &mut StataFormatter) {
    if !range.is_empty() {
        let slice = f.context().source_code().slice(range);
        let text_width =
            TextWidth::from_text(&f.context().source()[range], f.options().indent_width());
        f.write_element(FormatElement::SourceCodeSlice { slice, text_width });
    }
}
