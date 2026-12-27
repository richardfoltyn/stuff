use crate::NameKind;
use ruff_text_size::{Ranged, TextSize};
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

impl StoredResultReads {
    #[must_use]
    pub fn from_tokens(module: &ModModule, tokens: &Tokens, source: &str) -> Self {
        let mut reads = Self::default();
        // Programs and loops can execute out of source order.
        let revisit = module
            .body
            .iter()
            .any(|stmt| matches!(stmt, Stmt::Program(_) | Stmt::Block(_)));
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
        if kind == TokenKind::LocalMacro
            && text.contains("/*")
            && (text.contains("`e") || text.contains("`r"))
        {
            self.cmdline = Some(pos);
        }
        for marker in ["e(", "r("] {
            for (index, _) in text.match_indices(marker) {
                let before = &text[..index];
                if before.ends_with(|c: char| c.is_alphanumeric() || c == '_')
                    || kind == TokenKind::String && !before.ends_with('`') && !before.contains("`=")
                {
                    continue;
                }
                let tail = &text[index + marker.len()..];
                let key = tail.split(')').next().unwrap_or_default().trim();
                if kind == TokenKind::LocalMacro && key.contains("///") {
                    // A continuation can hide the key, even behind an
                    // annotation containing a closing parenthesis.
                    self.cmdline = Some(pos);
                    self.wexp = Some(pos);
                } else if let Some((prefix, _)) = key.split_once(['`', '$']) {
                    self.key(prefix.trim_end(), true, pos);
                } else {
                    self.key(key, false, pos);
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
        // For a possible read, exempt simple prefixes (removed by Stata)
        // and command keywords that do not produce stored command lines.
        self.computed.is_some_and(|last| end <= last)
            && !matches!(
                (kind, target),
                (NameKind::Prefix, "capture" | "quietly" | "noisily")
                    | (
                        NameKind::Command,
                        "matrix" | "display" | "program" | "forvalues" | "local" | "global"
                    )
            )
    }
}

/// The last source position where a command may still be observed.
#[must_use]
pub fn last_cmdline_read(module: &ModModule, tokens: &Tokens, source: &str) -> Option<TextSize> {
    StoredResultReads::from_tokens(module, tokens, source).last_cmdline_read()
}
