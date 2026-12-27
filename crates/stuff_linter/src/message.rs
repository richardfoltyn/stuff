use crate::registry::Rule;
use ruff_diagnostics::Fix;
use ruff_text_size::{Ranged, TextRange};

#[derive(Debug)]
pub struct Diagnostic {
    pub rule: Option<Rule>,
    pub range: TextRange,
    pub message: String,
    pub fix_title: Option<String>,
    pub fix: Option<Fix>,
}

impl Diagnostic {
    #[must_use]
    pub fn invalid_syntax(range: TextRange, message: String) -> Self {
        Self {
            rule: None,
            range,
            message,
            fix_title: None,
            fix: None,
        }
    }

    #[must_use]
    pub fn code(&self) -> &'static str {
        self.rule.map_or("invalid-syntax", Rule::noqa_code)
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
