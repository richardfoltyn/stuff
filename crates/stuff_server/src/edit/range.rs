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
            let row = position.line as usize;
            if row >= index.line_count() {
                // Clients can end a range at the start of the next line even
                // when the final line has no terminator.
                return (row == index.line_count()
                    && position.character == 0
                    && !text.ends_with(['\r', '\n']))
                .then(|| text.text_len());
            }
            let location = SourceLocation {
                line: OneIndexed::from_zero_indexed(row),
                character_offset: OneIndexed::from_zero_indexed(position.character as usize),
            };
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_through_an_unterminated_last_line() {
        for ending in ["\n", "\r\n", "\r"] {
            let text = format!("first{ending}🐦");
            let index = LineIndex::from_source_text(&text);
            let eof = Position::new(2, 0);
            for (encoding, column) in [
                (PositionEncoding::UTF8, 4),
                (PositionEncoding::UTF16, 2),
                (PositionEncoding::UTF32, 1),
            ] {
                let append = Range::new(Position::new(1, column), eof);
                let delete = Range::new(Position::new(1, 0), eof);
                assert_eq!(
                    append.to_text_range(&text, &index, encoding),
                    Some(TextRange::empty(text.text_len()))
                );
                let range = delete.to_text_range(&text, &index, encoding).unwrap();
                assert_eq!(&text[range], "🐦");
            }
        }
    }

    #[test]
    fn virtual_eof_requires_column_zero_and_no_trailing_newline() {
        let through = |text: &str, line, column| {
            Range::new(Position::new(0, 0), Position::new(line, column)).to_text_range(
                text,
                &LineIndex::from_source_text(text),
                PositionEncoding::UTF16,
            )
        };
        for text in ["gen x=1", ""] {
            assert_eq!(through(text, 1, 0), Some(TextRange::up_to(text.text_len())));
        }
        assert_eq!(through("a\nb", 2, 1), None);
        assert_eq!(through("a\nb", 3, 0), None);
        for text in ["a\n", "a\r\n", "a\r"] {
            assert_eq!(through(text, 2, 0), None);
        }
    }
}
