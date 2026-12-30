mod range;
mod replacement;
mod text_document;

use lsp_types::PositionEncodingKind;
pub(crate) use range::{RangeExt, ToRangeExt};
pub(crate) use replacement::Replacement;
pub use text_document::TextDocument;

/// Supported LSP position encodings in ascending order of preference.
#[derive(Default, Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum PositionEncoding {
    /// All LSP clients support UTF-16.
    #[default]
    UTF16,

    /// UTF-32 counts Unicode scalar values.
    UTF32,

    /// UTF-8 positions use native byte offsets.
    UTF8,
}

impl From<PositionEncoding> for ruff_source_file::PositionEncoding {
    fn from(value: PositionEncoding) -> Self {
        match value {
            PositionEncoding::UTF8 => Self::Utf8,
            PositionEncoding::UTF16 => Self::Utf16,
            PositionEncoding::UTF32 => Self::Utf32,
        }
    }
}

impl From<PositionEncoding> for PositionEncodingKind {
    fn from(value: PositionEncoding) -> Self {
        match value {
            PositionEncoding::UTF8 => lsp_types::PositionEncodingKind::UTF8,
            PositionEncoding::UTF16 => lsp_types::PositionEncodingKind::UTF16,
            PositionEncoding::UTF32 => lsp_types::PositionEncodingKind::UTF32,
        }
    }
}

impl TryFrom<&PositionEncodingKind> for PositionEncoding {
    type Error = ();

    fn try_from(value: &PositionEncodingKind) -> Result<Self, Self::Error> {
        match value {
            PositionEncodingKind::UTF8 => Ok(Self::UTF8),
            PositionEncodingKind::UTF16 => Ok(Self::UTF16),
            PositionEncodingKind::UTF32 => Ok(Self::UTF32),
            PositionEncodingKind::Custom(_) => Err(()),
        }
    }
}
