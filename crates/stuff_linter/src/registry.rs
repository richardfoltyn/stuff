pub use crate::codes::Rule;
pub type RuleSet = std::collections::BTreeSet<Rule>;

impl Rule {
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|r| r.noqa_code() == code)
    }
}

#[derive(Clone, Copy, serde::Serialize)]
pub struct Linter {
    pub prefix: &'static str,
    pub name: &'static str,
    #[serde(skip)]
    pub fix_note: &'static str,
}

impl Linter {
    pub const ABBREVIATIONS: Self = Self {
        prefix: "ABR",
        name: "Abbreviations",
        fix_note: " Reads of stored command text can make a fix unsafe.",
    };
    pub const COMMENTS: Self = Self {
        prefix: "C",
        name: "Comments",
        fix_note: "",
    };
    pub const ALL: &[Self] = &[Self::ABBREVIATIONS, Self::COMMENTS];
}

impl Rule {
    #[must_use]
    pub const fn linter(self) -> Linter {
        self.metadata().linter
    }

    #[must_use]
    pub const fn summary(self) -> &'static str {
        self.message_formats()[0]
    }

    #[must_use]
    pub const fn message_formats(self) -> &'static [&'static str] {
        self.metadata().message_formats
    }

    #[must_use]
    pub const fn fixable(self) -> crate::FixAvailability {
        self.metadata().fix_availability
    }

    #[must_use]
    pub const fn explanation(self) -> &'static str {
        self.metadata().explanation
    }
}
