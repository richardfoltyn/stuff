use ruff_text_size::{Ranged, TextRange};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub error: ParseErrorType,
    pub location: TextRange,
}
impl Ranged for ParseError {
    fn range(&self) -> TextRange {
        self.location
    }
}
impl std::ops::Deref for ParseError {
    type Target = ParseErrorType;
    fn deref(&self) -> &Self::Target {
        &self.error
    }
}
impl std::error::Error for ParseError {}
impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at byte range {:?}", self.error, self.location)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseErrorType {
    UnterminatedString,
    UnterminatedMacro,
    UnterminatedComment,
    InvalidDelimiter,
    ExpectedCommand,
    ExpectedName,
    ExpectedExpression,
    ExpectedAssignment,
    ExpectedClosingBrace,
    ExpectedEnd,
    UnexpectedClosingBrace,
    InlineClosingBrace,
    UnexpectedEnd,
    UnbalancedDelimiter,
    MissingSemicolon,
    NestingLimit,
}
impl fmt::Display for ParseErrorType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnterminatedString => "Unterminated string",
            Self::UnterminatedMacro => "Unterminated macro reference",
            Self::UnterminatedComment => "Unterminated block comment",
            Self::InvalidDelimiter => "Expected cr or ; after #delimit",
            Self::ExpectedCommand => "Expected a command",
            Self::ExpectedName => "Expected a name",
            Self::ExpectedExpression => "Expected an expression",
            Self::ExpectedAssignment => "Expected = and an expression",
            Self::ExpectedClosingBrace => "Expected a closing brace",
            Self::ExpectedEnd => "Expected end",
            Self::UnexpectedClosingBrace => "Unexpected closing brace",
            Self::InlineClosingBrace => "A closing brace must start a new statement",
            Self::UnexpectedEnd => "Unexpected end",
            Self::UnbalancedDelimiter => "Unbalanced parentheses or brackets",
            Self::MissingSemicolon => "Expected a semicolon",
            Self::NestingLimit => "Maximum nesting depth exceeded",
        })
    }
}
