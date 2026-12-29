use crate::{StataFormatOptions, comments::Comments};
use ruff_formatter::{FormatContext, SourceCode};
use ruff_text_size::{Ranged, TextRange, TextSize};
use stuff_stata_ast::{
    Delimiter, ModModule,
    token::{Token, TokenKind, Tokens},
};
use stuff_stata_index::Indexer;
use stuff_stata_parser::Parsed;
use stuff_stata_semantic::{SemanticModel, StoredResultReads};

#[derive(Debug)]
pub struct StataFormatContext<'a> {
    options: StataFormatOptions,
    contents: &'a str,
    tokens: &'a Tokens,
    pub(crate) comments: Comments<'a>,
    pub(crate) model: SemanticModel<'a>,
    pub(crate) reads: StoredResultReads,
    pub(crate) delimiter: Delimiter,
    pub(crate) indent_level: usize,
    /// Source offset shared by the soft breaks of one logical line.
    pub(crate) line_end: TextSize,
    pub(crate) preserve_line_breaks: bool,
    /// End of the last source slice emitted in document order.
    pub(crate) cursor: TextSize,
    pub(crate) newline: &'static str,
}

impl<'a> StataFormatContext<'a> {
    pub(crate) fn new(
        mut options: StataFormatOptions,
        contents: &'a str,
        trivia: &'a Indexer,
        parsed: &'a Parsed<ModModule>,
    ) -> Self {
        let tokens = parsed.tokens();
        // Use the first retained logical newline. Leading blank lines and
        // removable continuations can disappear between formatting passes.
        let first = tokens
            .iter()
            .skip_while(|t| {
                matches!(
                    t.kind(),
                    TokenKind::Bom | TokenKind::Whitespace | TokenKind::Newline
                )
            })
            .find(|t| t.kind() == TokenKind::Newline)
            .map(|t| &contents[t.range()]);
        let newline = match first {
            Some("\r\n") => "\r\n",
            None if contents.contains("\r\n") => "\r\n",
            _ if !contents.contains('\n') && contents.contains('\r') => {
                options.line_ending = ruff_formatter::printer::LineEnding::CarriageReturn;
                "\r"
            }
            _ => "\n",
        };
        Self {
            options,
            contents,
            tokens,
            comments: Comments::from_tokens(trivia, tokens, contents),
            model: SemanticModel::new(parsed.syntax(), tokens, contents),
            reads: StoredResultReads::from_tokens(parsed.syntax(), tokens, contents),
            delimiter: Delimiter::Cr,
            indent_level: 0,
            line_end: TextSize::default(),
            preserve_line_breaks: false,
            cursor: TextSize::default(),
            newline,
        }
    }

    pub(crate) fn source(&self) -> &'a str {
        self.contents
    }

    pub(crate) fn tokens(&self) -> &'a Tokens {
        self.tokens
    }

    pub(crate) fn significant(&self, range: TextRange) -> impl Iterator<Item = Token> + Clone + 'a {
        self.tokens
            .in_range(range)
            .iter()
            .copied()
            .filter(|t| !t.kind().is_trivia())
    }

    pub(crate) fn next(&self) -> Option<Token> {
        let i = self.tokens.partition_point(|t| t.start() < self.cursor);
        self.tokens[i..]
            .iter()
            .copied()
            .find(|t| !t.kind().is_trivia())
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
