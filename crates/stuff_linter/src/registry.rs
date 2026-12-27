pub use crate::codes::Rule;
pub type RuleSet = std::collections::BTreeSet<Rule>;

impl Rule {
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|r| r.noqa_code() == code)
    }
}
