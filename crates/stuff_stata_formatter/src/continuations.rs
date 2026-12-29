use crate::StataFormatContext;
use ruff_formatter::{
    FormatContext, FormatOptions, Formatted, PrintResult, Printed, SimpleFormatContext,
    prelude::{Document, FormatElement, TextWidth, Width},
};

/// Measure the actual layout, after the printer has chosen groups and fill
/// entries. Each logical line marks its chosen soft breaks and then its end.
/// Only the last such break can introduce a short final continuation.
pub(super) fn join(mut printed: Printed, context: &StataFormatContext) -> PrintResult<Printed> {
    let markers = printed.take_sourcemap();
    let code = printed.as_code();
    let options = context.options();
    let width = |line: &str| {
        TextWidth::from_text(line, options.indent_width())
            .width()
            .map_or(u32::MAX, Width::value)
    };
    let limit = u32::from(options.line_width()) + 5;
    let mut joined = String::new();
    let mut copied = 0;
    for line in markers.chunk_by(|a, b| a.source == b.source) {
        let [.., last, end] = line else { continue };
        let start = last.dest.to_usize();
        let end = end.dest.to_usize();
        let gap = &code[start..end];
        let Some(tail) = gap
            .strip_prefix(" ///")
            .unwrap_or(gap)
            .strip_prefix(context.newline)
        else {
            continue;
        };
        // A subsequent required break or multiline literal rules out this join.
        if tail.contains(['\n', '\r']) {
            continue;
        }
        let tail = tail.trim_start_matches([' ', '\t']);
        let suffix = code[end..].split(['\n', '\r']).next().unwrap();
        let tail_width = width(tail).saturating_add(width(suffix));
        if tail_width >= 10 {
            continue;
        }
        let head = code[..start].rsplit(['\n', '\r']).next().unwrap();
        // A semicolon has a tight separator, every other soft gap is a space.
        let space = !tail.starts_with(';');
        if width(head) > limit.saturating_sub(tail_width + u32::from(space)) {
            continue;
        }
        joined.push_str(&code[copied..start]);
        if space {
            joined.push(' ');
        }
        copied = end - tail.len();
    }
    if copied == 0 {
        return Ok(printed);
    }
    joined.push_str(&code[copied..]);
    // Keep the public Ruff result type. Print one literal element with LF
    // output so mixed line endings and all remaining bytes stay untouched.
    let document = Document::from(vec![FormatElement::Text {
        text: joined.into_boxed_str(),
        text_width: TextWidth::Multiline,
    }]);
    Formatted::new(document, SimpleFormatContext::default()).print()
}
