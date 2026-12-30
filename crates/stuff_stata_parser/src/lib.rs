pub use error::{ParseError, ParseErrorType};
pub use lexer::star_comment_tail;
pub use parser::ParseOptions;
use parser::Parser;
use stuff_stata_ast::{Mod, ModModule, Suite, token::Tokens};

mod error;
mod lexer;
mod parser;
mod token_source;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Module,
}

/// Parse a Stata module, rejecting invalid structure.
///
/// # Errors
/// Returns the first syntax error in source order.
pub fn parse_module(source: &str) -> Result<Parsed<ModModule>, ParseError> {
    let parsed = parse_unchecked(source, ParseOptions::from(Mode::Module));
    let Mod::Module(module) = parsed.syntax;
    Parsed {
        syntax: module,
        tokens: parsed.tokens,
        errors: parsed.errors,
    }
    .into_result()
}

/// # Errors
/// Returns the first syntax error in source order.
pub fn parse(source: &str, options: ParseOptions) -> Result<Parsed<Mod>, ParseError> {
    parse_unchecked(source, options).into_result()
}

#[must_use]
pub fn parse_unchecked(source: &str, options: ParseOptions) -> Parsed<Mod> {
    Parser::new(source, options).parse()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed<T> {
    syntax: T,
    tokens: Tokens,
    errors: Vec<ParseError>,
}
impl<T> Parsed<T> {
    #[must_use]
    pub fn syntax(&self) -> &T {
        &self.syntax
    }
    #[must_use]
    pub fn tokens(&self) -> &Tokens {
        &self.tokens
    }
    #[must_use]
    pub fn errors(&self) -> &[ParseError] {
        &self.errors
    }
    #[must_use]
    pub fn has_valid_syntax(&self) -> bool {
        self.errors.is_empty()
    }
    #[must_use]
    pub fn has_syntax_errors(&self) -> bool {
        !self.has_valid_syntax()
    }
    #[must_use]
    pub fn into_syntax(self) -> T {
        self.syntax
    }
    /// # Errors
    /// Returns the first syntax error in source order.
    pub fn into_result(self) -> Result<Self, ParseError> {
        if let Some(error) = self.errors.first() {
            Err(error.clone())
        } else {
            Ok(self)
        }
    }
}
impl Parsed<ModModule> {
    #[must_use]
    pub fn suite(&self) -> &Suite {
        &self.syntax.body
    }
    #[must_use]
    pub fn into_suite(self) -> Suite {
        self.syntax.body
    }
}
