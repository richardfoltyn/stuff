use crate::registry::Rule;

#[derive(Clone, Copy, serde::Serialize)]
pub enum FixAvailability {
    Always,
    None,
}

impl std::fmt::Display for FixAvailability {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Self::Always => "Fix is always available.",
            Self::None => "Fix is not available.",
        })
    }
}

pub trait ViolationMetadata {
    const MESSAGE_FORMATS: &'static [&'static str];
    fn rule() -> Rule;
}

pub trait Violation: ViolationMetadata + Sized {
    const FIX_AVAILABILITY: FixAvailability = FixAvailability::None;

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
    const FIX_AVAILABILITY: FixAvailability = FixAvailability::Always;

    fn message(&self) -> String {
        AlwaysFixableViolation::message(self)
    }
    fn fix_title(&self) -> Option<String> {
        Some(AlwaysFixableViolation::fix_title(self))
    }
}
