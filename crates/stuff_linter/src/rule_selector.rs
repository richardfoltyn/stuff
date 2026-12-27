use crate::registry::Rule;
use std::str::FromStr;

#[derive(Clone, Debug, Eq, PartialEq, serde::Deserialize)]
#[serde(try_from = "String")]
pub enum RuleSelector {
    All,
    Prefix { prefix: String },
    Rule(Rule),
}

impl FromStr for RuleSelector {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value == "ALL" {
            Ok(Self::All)
        } else if let Some(rule) = Rule::from_code(value) {
            Ok(Self::Rule(rule))
        } else if Rule::ALL.iter().any(|rule| {
            let code = rule.noqa_code();
            code.starts_with(value) && value.len() >= code.trim_end_matches(char::is_numeric).len()
        }) {
            Ok(Self::Prefix {
                prefix: value.to_owned(),
            })
        } else {
            Err(format!("Unknown rule selector: {value}"))
        }
    }
}

impl TryFrom<String> for RuleSelector {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl RuleSelector {
    #[must_use]
    pub fn specificity(&self) -> usize {
        match self {
            Self::All => 0,
            Self::Prefix { prefix } => prefix.len(),
            Self::Rule(_) => usize::MAX,
        }
    }

    #[must_use]
    pub fn matches(&self, rule: Rule) -> bool {
        match self {
            Self::All => true,
            Self::Prefix { prefix } => rule.noqa_code().starts_with(prefix),
            Self::Rule(exact) => *exact == rule,
        }
    }
}
