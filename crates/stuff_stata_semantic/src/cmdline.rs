use crate::NameKind;
use ruff_text_size::{Ranged, TextRange, TextSize};
use stuff_stata_ast::{
    ModModule, ProtectedKind, Stmt,
    token::{Token, TokenKind, Tokens},
};

/// Positions up to which an edit could be observed via a stored result.
#[derive(Debug, Default)]
pub struct StoredResultReads {
    cmdline: Option<TextSize>,
    computed: Option<TextSize>,
    wexp: Option<TextSize>,
}

// Programs and loops can execute out of source order. Embedded code can
// also define a function that a later command invokes.
fn may_revisit(stmt: &Stmt, tokens: &Tokens) -> bool {
    match stmt {
        Stmt::Program(_) | Stmt::Block(_) => true,
        Stmt::If(branch) => may_revisit(&branch.body, tokens),
        Stmt::Protected(node) => matches!(node.kind, ProtectedKind::Mata | ProtectedKind::Python),
        // A macro in the command name or a prefix can execute a read
        // stored earlier by local or global. Ignore ordinary arguments.
        Stmt::Command(command) => tokens
            .in_range(TextRange::new(command.start(), command.name.end()))
            .iter()
            .any(|token| token.kind().is_macro()),
        Stmt::Macro(_) | Stmt::Directive(_) => false,
    }
}

impl StoredResultReads {
    #[must_use]
    pub fn from_tokens(module: &ModModule, tokens: &Tokens, source: &str) -> Self {
        let mut reads = Self::default();
        let revisit = module.body.iter().any(|stmt| may_revisit(stmt, tokens));
        for (index, token) in tokens.iter().enumerate() {
            let text = &source[token.range()];
            let pos = if revisit { module.end() } else { token.start() };
            match token.kind() {
                // Unlike embedded code, documentation after exit cannot
                // inspect the spelling of earlier commands.
                TokenKind::Protected
                    if matches!(module.body.last(), Some(Stmt::Protected(p))
                        if p.kind == ProtectedKind::Exit && p.body == token.range()) =>
                {
                    break;
                }
                TokenKind::Name if matches!(text, "e" | "r") => {
                    reads.argument(&tokens[index + 1..], source, pos);
                }
                TokenKind::String
                | TokenKind::LocalMacro
                | TokenKind::GlobalMacro
                | TokenKind::Protected => {
                    reads.embedded(text, token.kind(), pos);
                }
                _ => {}
            }
        }
        reads
    }

    fn key(&mut self, name: &str, dynamic: bool, pos: TextSize) {
        if dynamic {
            // A literal prefix can rule out both sensitive fields even
            // when the rest is computed, as in r(t`index').
            if "cmdline".starts_with(name) || "wexp".starts_with(name) {
                self.computed = Some(pos);
            }
        } else if name == "cmdline" {
            self.cmdline = Some(pos);
        } else if name == "wexp" {
            self.wexp = Some(pos);
        }
    }

    // Stata removes block comments before evaluating e(cmd/*...*/line).
    fn argument(&mut self, tail: &[Token], source: &str, pos: TextSize) {
        let mut parts = tail.iter().filter(|token| !token.kind().is_trivia());
        if parts.next().map(Token::kind) != Some(TokenKind::Lpar) {
            return;
        }
        let mut key = String::new();
        for part in parts {
            match part.kind() {
                TokenKind::Name => key.push_str(&source[part.range()]),
                TokenKind::Rpar => return self.key(&key, false, pos),
                kind if kind.is_macro() => return self.key(&key, true, pos),
                _ => return,
            }
        }
    }

    // A quoted expansion, extended macro or embedded language may contain
    // the whole read in one token. A literal string like "e(`name')" only
    // constructs a name, while "`e(`name')'" actually looks up the result.
    fn embedded(&mut self, text: &str, kind: TokenKind, pos: TextSize) {
        let stripped;
        let text = if kind.is_macro() && text.contains("/*") {
            stripped = without_block_comments(text);
            &stripped
        } else {
            text
        };
        // In strings, only direct expansions or evaluated and extended
        // macros can read results. Search the prefix just once per string.
        let expansion = if kind == TokenKind::String {
            text.as_bytes()
                .windows(2)
                .position(|pair| matches!(pair, b"`=" | b"`:"))
                .unwrap_or(text.len())
        } else {
            0
        };
        for marker in ["e(", "r("] {
            for (index, _) in text.match_indices(marker) {
                let before = &text[..index];
                if before.ends_with(|c: char| c.is_alphanumeric() || c == '_')
                    || index < expansion && !before.ends_with('`')
                {
                    continue;
                }
                let tail = &text[index + marker.len()..];
                // Stop at a nested call as well, so even repeated incomplete
                // markers cannot make the scan quadratic.
                let end = tail.find(['(', ')', '`', '$']).unwrap_or(tail.len());
                let key = tail[..end].trim();
                if kind.is_macro() && key.contains("///") {
                    // A continuation can hide the key, even behind an
                    // annotation containing a closing parenthesis.
                    self.cmdline = Some(pos);
                    self.wexp = Some(pos);
                } else {
                    self.key(key, tail[end..].starts_with(['`', '$']), pos);
                }
            }
        }
    }

    #[must_use]
    pub fn last_cmdline_read(&self) -> Option<TextSize> {
        self.cmdline.max(self.computed)
    }

    #[must_use]
    pub fn observes_weight(&self, pos: TextSize) -> bool {
        self.wexp.is_some_and(|last| pos < last)
    }

    #[must_use]
    pub fn observes_spelling(&self, end: TextSize, kind: NameKind, target: &str) -> bool {
        if matches!(kind, NameKind::Weight { declaration: true }) {
            return false;
        }
        if self.cmdline.is_some_and(|last| end <= last) {
            return true;
        }
        // Keep the existing conservative rule for literal cmdline reads.
        // For a possible read, exempt prefixes stripped by Stata
        // and command keywords that do not produce stored command lines.
        self.computed.is_some_and(|last| end <= last)
            && !matches!(
                (kind, target),
                (NameKind::Prefix { stripped: true }, _)
                    | (
                        NameKind::Command,
                        "matrix" | "display" | "program" | "forvalues" | "local" | "global"
                    )
            )
    }
}

// Stata removes nested block comments before expanding a macro.
// Quotes and block delimiters in a line comment have no effect.
fn without_block_comments(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut comment_depth: usize = 0;
    let mut quoted = false;
    let mut compound_depth: usize = 0;
    let mut slash_allowed = false;
    while let Some(c) = chars.next() {
        let unquoted = !quoted && compound_depth == 0;
        if unquoted && c == '/' && chars.next_if_eq(&'*').is_some() {
            comment_depth += 1;
        } else if comment_depth > 0 {
            if c == '*' && chars.next_if_eq(&'/').is_some() {
                comment_depth -= 1;
            }
        } else if unquoted && slash_allowed && c == '/' && chars.next_if_eq(&'/').is_some() {
            result.push_str("//");
            result.extend(chars.by_ref().take_while(|c| !matches!(c, '\r' | '\n')));
            result.push('\n');
            continue;
        } else if !quoted && c == '`' && chars.next_if_eq(&'"').is_some() {
            compound_depth += 1;
            result.push_str("`\"");
        } else if compound_depth > 0 && c == '"' && chars.next_if_eq(&'\'').is_some() {
            compound_depth -= 1;
            result.push_str("\"'");
        } else {
            if compound_depth == 0 && c == '"' {
                quoted = !quoted;
            }
            result.push(c);
        }
        slash_allowed = c.is_whitespace();
    }
    result
}

/// The last source position where a command may still be observed.
#[must_use]
pub fn last_cmdline_read(module: &ModModule, tokens: &Tokens, source: &str) -> Option<TextSize> {
    StoredResultReads::from_tokens(module, tokens, source).last_cmdline_read()
}

#[cfg(test)]
mod tests {
    use super::*;
    use stuff_stata_ast::StmtProtected;

    #[test]
    fn data_and_documentation_do_not_defer_reads() {
        for kind in [
            ProtectedKind::Input,
            ProtectedKind::Byobs,
            ProtectedKind::Exit,
        ] {
            let range = TextRange::default();
            let node = StmtProtected::new(kind, vec![], range, range, None);
            assert!(!may_revisit(&Stmt::Protected(node), &Tokens::new(vec![])));
        }
    }

    #[test]
    fn embedded_result_keys() {
        let pos = TextSize::new(1);
        for (text, kind, cmdline, weight) in [
            ("`e(w/*c*/exp)'", TokenKind::LocalMacro, false, true),
            (
                "`=length(r(w/* /*)*/ */exp))'",
                TokenKind::LocalMacro,
                false,
                true,
            ),
            (
                "`: di e/*x*/(cmd/*)*/line)'",
                TokenKind::LocalMacro,
                true,
                false,
            ),
            (
                "`=e(o/*cmdline*/ther)'",
                TokenKind::LocalMacro,
                false,
                false,
            ),
            (
                "`=length(\"/*\") + e(w/*c*/exp)'",
                TokenKind::LocalMacro,
                false,
                true,
            ),
            (
                r#"`=length(`"a " b"') + length(e(w/*c*/exp))'"#,
                TokenKind::LocalMacro,
                false,
                true,
            ),
            (
                r#"`=length(`"`"a " b"'"') + length(r(cmd/*c*/line))'"#,
                TokenKind::LocalMacro,
                true,
                false,
            ),
            (
                r#"`=length(`"/*"') + length(`" // "') + length(e(cmd/*c*/line))'"#,
                TokenKind::LocalMacro,
                true,
                false,
            ),
            ("\"`: di r(cmdline)'\"", TokenKind::String, true, false),
            ("\"`: di e(wexp)'\"", TokenKind::String, false, true),
            ("\"`e(cmd/*c*/line)'\"", TokenKind::String, false, false),
            (
                "\"e(cmdline) `: di r(wexp)'\"",
                TokenKind::String,
                false,
                true,
            ),
        ] {
            let mut reads = StoredResultReads::default();
            reads.embedded(text, kind, pos);
            assert_eq!(reads.last_cmdline_read(), cmdline.then_some(pos), "{text}");
            assert_eq!(reads.observes_weight(TextSize::default()), weight, "{text}");
        }
    }
}
