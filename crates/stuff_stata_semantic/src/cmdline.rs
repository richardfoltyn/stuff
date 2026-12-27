use ruff_text_size::{Ranged, TextSize};
use stuff_stata_ast::{
    ModModule, Stmt,
    token::{Token, TokenKind, Tokens},
};

/// Stata accepts both e(cmdline) and e(cmd/* comment */line). The lossless
/// token stream keeps the individual fragments on either side of the comment.
fn has_cmdline_argument(source: &str, tail: &[Token]) -> bool {
    let mut parts = tail.iter().filter(|token| !token.kind().is_trivia());
    if parts.next().map(Token::kind) != Some(TokenKind::Lpar) {
        return false;
    }
    let mut remaining = "cmdline";
    for token in parts {
        if remaining.is_empty() {
            return token.kind() == TokenKind::Rpar;
        }
        let Some(rest) = remaining.strip_prefix(&source[token.range()]) else {
            return false;
        };
        remaining = rest;
    }
    false
}

/// A later read of stored command text can observe even a spelling-only edit.
/// Macro expansions may be inside one token.
fn last_read(source: &str, tokens: &Tokens) -> Option<TextSize> {
    if !source.contains("cmdline") && !source.contains("/*") {
        return None;
    }
    for (index, token) in tokens.iter().enumerate().rev() {
        let text = &source[token.range()];
        match token.kind() {
            TokenKind::Name
                if matches!(text, "e" | "r")
                    && has_cmdline_argument(source, &tokens[index + 1..]) =>
            {
                return Some(token.start());
            }
            // Stata removes comments inside a bare macro reference before
            // expansion. Keep possible split stored-result names conservative.
            TokenKind::LocalMacro
                if text.contains("/*") && (text.contains("`e") || text.contains("`r")) =>
            {
                return Some(token.start());
            }
            TokenKind::String
            | TokenKind::LocalMacro
            | TokenKind::GlobalMacro
            | TokenKind::Protected
                if text.contains("cmdline")
                    && (text.contains('`') || token.kind() == TokenKind::Protected)
                    && (text.contains("e(") || text.contains("r(")) =>
            {
                return Some(token.start());
            }
            _ => {}
        }
    }
    None
}

/// The last source position where a command may still be observed.
#[must_use]
pub fn last_cmdline_read(module: &ModModule, tokens: &Tokens, source: &str) -> Option<TextSize> {
    let last = last_read(source, tokens)?;
    // A program body or loop can execute after a call written further down
    // the file. Source order alone cannot bound the lifetime of those reads.
    if module
        .body
        .iter()
        .any(|stmt| matches!(stmt, Stmt::Program(_) | Stmt::Block(_)))
    {
        Some(module.end())
    } else {
        Some(last)
    }
}
