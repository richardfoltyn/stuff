use super::{PositionEncoding, RangeExt, Replacement, ToRangeExt};
use anyhow::{Context, Result, ensure};
use lsp_types::{TextDocumentContentChangeEvent, TextEdit};
use ruff_source_file::LineIndex;

/// A synchronized version of an open editor buffer.
#[derive(Clone, Debug)]
pub struct TextDocument {
    contents: String,
    index: LineIndex,
    version: i32,
}

impl TextDocument {
    #[must_use]
    pub fn new(contents: String, version: i32) -> Self {
        let index = LineIndex::from_source_text(&contents);
        Self {
            contents,
            index,
            version,
        }
    }

    #[must_use]
    pub fn contents(&self) -> &str {
        &self.contents
    }

    pub(crate) fn version(&self) -> i32 {
        self.version
    }

    pub(crate) fn edit(&self, modified: &str, encoding: PositionEncoding) -> TextEdit {
        let replacement = Replacement::between(
            &self.contents,
            self.index.line_starts(),
            modified,
            LineIndex::from_source_text(modified).line_starts(),
        );
        TextEdit {
            range: replacement
                .source_range
                .to_range(&self.contents, &self.index, encoding),
            new_text: modified[replacement.modified_range].to_owned(),
        }
    }

    /// Apply a single notification atomically. Each range refers to the result
    /// of all preceding changes in the notification.
    ///
    /// # Errors
    /// Returns an error for an invalid range or a non-increasing version.
    pub fn apply_changes(
        &mut self,
        changes: Vec<TextDocumentContentChangeEvent>,
        new_version: i32,
        encoding: PositionEncoding,
    ) -> Result<()> {
        ensure!(new_version > self.version, "Out-of-order document version");
        let mut contents = self.contents.clone();
        let mut index = self.index.clone();
        for change in changes {
            match change {
                TextDocumentContentChangeEvent::TextDocumentContentChangePartial(partial) => {
                    let range = partial
                        .range
                        .to_text_range(&contents, &index, encoding)
                        .context("Invalid document edit range")?;
                    contents.replace_range(
                        range.start().to_usize()..range.end().to_usize(),
                        &partial.text,
                    );
                }
                TextDocumentContentChangeEvent::TextDocumentContentChangeWholeDocument(full) => {
                    contents = full.text;
                }
            }
            index = LineIndex::from_source_text(&contents);
        }
        *self = Self {
            contents,
            index,
            version: new_version,
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lsp_types::{Position, Range, TextDocumentContentChangePartial};

    fn change(start: u32, end: u32, text: &str) -> TextDocumentContentChangeEvent {
        TextDocumentContentChangePartial::new(
            Range::new(Position::new(0, start), Position::new(0, end)),
            None,
            text.into(),
        )
        .into()
    }

    #[test]
    fn incremental_changes_respect_encoding_and_crlf() {
        for (encoding, column) in [
            (PositionEncoding::UTF8, 4),
            (PositionEncoding::UTF16, 2),
            (PositionEncoding::UTF32, 1),
        ] {
            let mut document = TextDocument::new("🐦x\r\nnext".into(), 0);
            document
                .apply_changes(
                    vec![
                        change(column, column + 1, "abc"),
                        change(column, column + 1, ""),
                        change(column + 2, column + 2, "d"),
                        change(200, 300, "!"),
                    ],
                    1,
                    encoding,
                )
                .unwrap();
            assert_eq!(document.contents(), "🐦bcd!\r\nnext");
        }
    }

    #[test]
    fn invalid_changes_are_atomic() {
        for encoding in [PositionEncoding::UTF8, PositionEncoding::UTF16] {
            let mut document = TextDocument::new("🐦ab".into(), 1);
            assert!(
                document
                    .apply_changes(vec![change(1, 1, "x")], 2, encoding)
                    .is_err()
            );
            assert!(
                document
                    .apply_changes(vec![change(0, 0, "z"), change(2, 1, "")], 2, encoding)
                    .is_err()
            );
            assert!(
                document
                    .apply_changes(vec![change(0, 0, "z")], 1, encoding)
                    .is_err()
            );
            assert_eq!(document.contents(), "🐦ab");
            assert_eq!(document.version(), 1);
        }
    }
}
