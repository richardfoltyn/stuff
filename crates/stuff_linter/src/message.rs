use crate::registry::Rule;
use ruff_diagnostics::Fix;
use ruff_text_size::{Ranged, TextRange};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticKind {
    Rule(Rule),
    InvalidSyntax,
    IoError,
    InternalError,
}

#[derive(Debug)]
pub struct Diagnostic {
    pub kind: DiagnosticKind,
    pub range: TextRange,
    pub message: String,
    pub fix_title: Option<String>,
    pub fix: Option<Fix>,
}

impl Diagnostic {
    #[must_use]
    pub fn invalid_syntax(range: TextRange, message: String) -> Self {
        Self {
            kind: DiagnosticKind::InvalidSyntax,
            range,
            message,
            fix_title: None,
            fix: None,
        }
    }

    #[must_use]
    pub fn io_error(message: String) -> Self {
        Self {
            kind: DiagnosticKind::IoError,
            range: TextRange::default(),
            message,
            fix_title: None,
            fix: None,
        }
    }

    #[must_use]
    pub const fn rule(&self) -> Option<Rule> {
        match self.kind {
            DiagnosticKind::Rule(rule) => Some(rule),
            DiagnosticKind::InvalidSyntax
            | DiagnosticKind::IoError
            | DiagnosticKind::InternalError => None,
        }
    }

    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self.kind {
            DiagnosticKind::Rule(rule) => rule.noqa_code(),
            DiagnosticKind::InvalidSyntax => "invalid-syntax",
            DiagnosticKind::InternalError => "internal-error",
            DiagnosticKind::IoError => "E902",
        }
    }

    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self.kind {
            DiagnosticKind::Rule(rule) => rule.name(),
            DiagnosticKind::InvalidSyntax => "invalid-syntax",
            DiagnosticKind::InternalError => "internal-error",
            DiagnosticKind::IoError => "io-error",
        }
    }

    pub fn set_fix(&mut self, fix: Fix) {
        self.fix = Some(fix);
    }
}

impl Ranged for Diagnostic {
    fn range(&self) -> TextRange {
        self.range
    }
}
