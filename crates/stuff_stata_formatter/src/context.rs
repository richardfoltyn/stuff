use crate::{StataFormatOptions, comments::Comments};
use ruff_formatter::{FormatContext, SourceCode};
use stuff_stata_index::Indexer;

#[derive(Debug)]
pub struct StataFormatContext<'a> {
    options: StataFormatOptions,
    contents: &'a str,
    pub(crate) comments: Comments<'a>,
    pub(crate) indent_level: usize,
}

impl<'a> StataFormatContext<'a> {
    pub(crate) fn new(options: StataFormatOptions, contents: &'a str, trivia: &'a Indexer) -> Self {
        Self {
            options,
            contents,
            comments: Comments::new(trivia),
            indent_level: 0,
        }
    }

    pub(crate) fn source(&self) -> &'a str {
        self.contents
    }
}

impl FormatContext for StataFormatContext<'_> {
    type Options = StataFormatOptions;
    fn options(&self) -> &Self::Options {
        &self.options
    }
    fn source_code(&self) -> SourceCode<'_> {
        SourceCode::new(self.contents)
    }
}
