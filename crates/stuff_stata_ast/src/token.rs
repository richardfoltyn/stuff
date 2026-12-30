use ruff_text_size::{Ranged, TextRange};
mod tokens;
pub use tokens::Tokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    kind: TokenKind,
    range: TextRange,
    unclosed_string: bool,
    comment_to_eof: bool,
}

impl Token {
    #[must_use]
    pub const fn new(kind: TokenKind, range: TextRange) -> Self {
        Self {
            kind,
            range,
            unclosed_string: false,
            comment_to_eof: matches!(kind, TokenKind::BlockCommentToEof),
        }
    }
    #[must_use]
    pub const fn unclosed_string(range: TextRange) -> Self {
        Self {
            unclosed_string: true,
            ..Self::new(TokenKind::String, range)
        }
    }
    #[must_use]
    pub const fn star_comment(range: TextRange, comment_to_eof: bool) -> Self {
        Self {
            comment_to_eof,
            ..Self::new(TokenKind::StarComment, range)
        }
    }
    /// The comment runs through EOF, including any final line ending.
    #[must_use]
    pub const fn is_comment_to_eof(&self) -> bool {
        self.comment_to_eof
    }
    /// Some commands accept a string that consumes the rest of the line.
    #[must_use]
    pub const fn is_unclosed_string(&self) -> bool {
        self.unclosed_string
    }
    #[must_use]
    pub const fn kind(&self) -> TokenKind {
        self.kind
    }
    #[must_use]
    pub const fn as_tuple(&self) -> (TokenKind, TextRange) {
        (self.kind, self.range)
    }
}
impl Ranged for Token {
    fn range(&self) -> TextRange {
        self.range
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Bom,
    Whitespace,
    Comment,
    StarComment,
    BlockComment,
    /// A standalone comment whose contents extend through EOF.
    BlockCommentToEof,
    Continuation,
    NonLogicalNewline,
    Newline,
    Semicolon,
    Directive,
    Name,
    Number,
    String,
    LocalMacro,
    GlobalMacro,
    Lpar,
    Rpar,
    Lsqb,
    Rsqb,
    Lbrace,
    Rbrace,
    Comma,
    Colon,
    Equal,
    Operator,
    Other,
    Protected,
    EndOfFile,
}
impl TokenKind {
    #[must_use]
    pub const fn is_trivia(self) -> bool {
        matches!(
            self,
            Self::Bom
                | Self::Whitespace
                | Self::Comment
                | Self::StarComment
                | Self::BlockComment
                | Self::BlockCommentToEof
                | Self::Continuation
                | Self::NonLogicalNewline
        )
    }
    #[must_use]
    pub const fn is_comment(self) -> bool {
        matches!(
            self,
            Self::Comment
                | Self::StarComment
                | Self::BlockComment
                | Self::BlockCommentToEof
                | Self::Continuation
        )
    }
    #[must_use]
    pub const fn is_boundary(self) -> bool {
        matches!(self, Self::Newline | Self::Semicolon | Self::EndOfFile)
    }
    #[must_use]
    pub const fn is_macro(self) -> bool {
        matches!(self, Self::LocalMacro | Self::GlobalMacro)
    }
    #[must_use]
    pub const fn is_name_part(self) -> bool {
        matches!(self, Self::Name | Self::Number) || self.is_macro()
    }
}
