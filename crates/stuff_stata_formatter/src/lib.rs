mod comments;
pub mod context;
mod module;
pub mod options;
mod statement;
mod verbatim;

pub use context::StataFormatContext;
use module::mod_module::FormatModModule;
pub use options::StataFormatOptions;
pub use ruff_formatter::Printed;
use ruff_formatter::{
    FormatError, FormatRefWithRule, FormatResult, Formatted, PrintError, format,
    formatter::Formatter,
};
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::{ModModule, token::TokenKind};
use stuff_stata_index::Indexer;
use stuff_stata_parser::{ParseError, Parsed, parse_module};

type StataFormatter<'ast, 'buf, 'state> = Formatter<'buf, 'state, StataFormatContext<'ast>>;

trait FormatNodeRule<N: Ranged> {
    fn fmt_fields(&self, node: &N, f: &mut StataFormatter) -> FormatResult<()>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum FormatModuleError {
    ParseError(ParseError),
    FormatError(FormatError),
    PrintError(PrintError),
    InvalidOutput,
}

impl FormatModuleError {
    #[must_use]
    pub fn range(&self) -> Option<TextRange> {
        if let Self::ParseError(err) = self {
            Some(err.range())
        } else {
            None
        }
    }
}

impl std::fmt::Display for FormatModuleError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::ParseError(err) => err.error.fmt(f),
            Self::FormatError(err) => err.fmt(f),
            Self::PrintError(err) => err.fmt(f),
            Self::InvalidOutput => f.write_str("Formatting changed Stata syntax or trivia"),
        }
    }
}
impl std::error::Error for FormatModuleError {}

/// # Errors
/// Returns an error if parsing, formatting, printing or output validation fails.
pub fn format_module_source(
    source: &str,
    options: StataFormatOptions,
) -> Result<Printed, FormatModuleError> {
    let parsed = parse_module(source).map_err(FormatModuleError::ParseError)?;
    let trivia = Indexer::from_tokens(parsed.tokens(), source);
    let formatted = format_module_ast(&parsed, &trivia, source, options)
        .map_err(FormatModuleError::FormatError)?;
    let printed = formatted.print().map_err(FormatModuleError::PrintError)?;
    let output = printed.as_code();
    if source != output {
        let reparsed = parse_module(output).map_err(|_| FormatModuleError::InvalidOutput)?;
        if !significant_tokens(&parsed, source).eq(significant_tokens(&reparsed, output)) {
            return Err(FormatModuleError::InvalidOutput);
        }
    }
    Ok(printed)
}

// Include comments, protected bytes, macros and physical and logical boundaries.
fn significant_tokens<'a>(
    parsed: &'a Parsed<ModModule>,
    source: &'a str,
) -> impl Iterator<Item = (TokenKind, &'a str)> {
    parsed
        .tokens()
        .iter()
        .filter(|t| t.kind() != TokenKind::Whitespace)
        .map(|t| (t.kind(), &source[t.range()]))
}

/// Lower a checked parse and its trivia into a printer document.
///
/// # Errors
/// Returns an error if the node rules cannot construct a valid document.
pub fn format_module_ast<'a>(
    parsed: &'a Parsed<ModModule>,
    trivia: &'a Indexer,
    source: &'a str,
    options: StataFormatOptions,
) -> FormatResult<Formatted<StataFormatContext<'a>>> {
    format!(
        StataFormatContext::new(options, source, trivia),
        [FormatRefWithRule::new(parsed.syntax(), FormatModModule)]
    )
}
