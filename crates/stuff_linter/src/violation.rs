use crate::registry::Rule;

pub trait ViolationMetadata {
    fn rule() -> Rule;
}

pub trait Violation: ViolationMetadata + Sized {
    fn into_diagnostic(self, range: ruff_text_size::TextRange) -> crate::message::Diagnostic {
        crate::message::Diagnostic {
            kind: crate::message::DiagnosticKind::Rule(Self::rule()),
            range,
            message: self.message(),
            fix_title: self.fix_title(),
            fix: None,
        }
    }
    fn message(&self) -> String;
    fn fix_title(&self) -> Option<String> {
        None
    }
}

pub trait AlwaysFixableViolation: ViolationMetadata {
    fn message(&self) -> String;
    fn fix_title(&self) -> String;
}

impl<V: AlwaysFixableViolation> Violation for V {
    fn message(&self) -> String {
        AlwaysFixableViolation::message(self)
    }
    fn fix_title(&self) -> Option<String> {
        Some(AlwaysFixableViolation::fix_title(self))
    }
}
