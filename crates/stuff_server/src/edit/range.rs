use crate::PositionEncoding;
use lsp_types::{Position, Range};
use ruff_source_file::{LineIndex, OneIndexed, SourceLocation};
use ruff_text_size::{TextLen, TextRange};

pub(crate) trait RangeExt {
    fn to_text_range(
        &self,
        text: &str,
        index: &LineIndex,
        encoding: PositionEncoding,
    ) -> Option<TextRange>;
}

impl RangeExt for Range {
    fn to_text_range(
        &self,
        text: &str,
        index: &LineIndex,
        encoding: PositionEncoding,
    ) -> Option<TextRange> {
        if (self.start.line, self.start.character) > (self.end.line, self.end.character) {
            return None;
        }
        let offset = |position: Position| {
            let location = SourceLocation {
                line: OneIndexed::from_zero_indexed(position.line as usize),
                character_offset: OneIndexed::from_zero_indexed(position.character as usize),
            };
            if location.line.get() > index.line_count() {
                return None;
            }
            // LSP clamps overlong columns before the line ending. LineIndex
            // includes the terminator and rounds up a split UTF-16 surrogate.
            let range = index.line_range(location.line, text);
            let line = text[range].trim_end_matches(['\r', '\n']);
            let end = range.start() + line.text_len();
            let byte = index.offset(location, text, encoding.into()).min(end);
            (text.is_char_boundary(byte.to_usize())
                && index.source_location(byte, text, encoding.into()) <= location)
                .then_some(byte)
        };
        let start = offset(self.start)?;
        let end = offset(self.end)?;
        Some(TextRange::new(start, end))
    }
}

pub(crate) trait ToRangeExt {
    fn to_range(&self, text: &str, index: &LineIndex, encoding: PositionEncoding) -> Range;
}

impl ToRangeExt for TextRange {
    fn to_range(&self, text: &str, index: &LineIndex, encoding: PositionEncoding) -> Range {
        let position = |byte| {
            let location = index.source_location(byte, text, encoding.into());
            Position {
                line: u32::try_from(location.line.to_zero_indexed()).expect("line fits in u32"),
                character: u32::try_from(location.character_offset.to_zero_indexed())
                    .expect("character fits in u32"),
            }
        };
        Range::new(position(self.start()), position(self.end()))
    }
}
