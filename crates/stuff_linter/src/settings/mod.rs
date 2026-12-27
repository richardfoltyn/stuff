pub mod flags;
pub mod rule_table;
pub mod types;

use crate::registry::Rule;
use rule_table::RuleTable;
use std::path::Path;
use types::PerFileIgnore;

#[derive(Debug, Clone)]
pub struct LinterSettings {
    pub exclude: Vec<types::FilePattern>,
    pub rules: RuleTable,
    pub per_file_ignores: Vec<PerFileIgnore>,
}

impl LinterSettings {
    #[cfg(test)]
    pub(crate) fn for_rule(rule: Rule) -> Self {
        let mut rules = RuleTable::default();
        rules.enable(rule, true);
        Self {
            rules,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn rules_for_path(&self, path: &Path) -> RuleTable {
        let mut rules = self.rules.clone();
        for ignore in &self.per_file_ignores {
            if ignore.pattern.is_match(path) != ignore.negated {
                for &rule in &ignore.rules {
                    rules.disable(rule);
                }
            }
        }
        rules
    }
}

impl Default for LinterSettings {
    fn default() -> Self {
        let mut rules = RuleTable::default();
        for &rule in Rule::ALL {
            rules.enable(rule, true);
        }
        Self {
            rules,
            exclude: Vec::new(),
            per_file_ignores: Vec::new(),
        }
    }
}
