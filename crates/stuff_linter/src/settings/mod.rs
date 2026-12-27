pub mod flags;
pub mod rule_table;
pub mod types;

use crate::registry::Rule;
use rule_table::RuleTable;
use types::PerFileIgnore;

#[derive(Debug, Clone)]
pub struct LinterSettings {
    pub exclude: Vec<types::FilePattern>,
    pub rules: RuleTable,
    pub per_file_ignores: Vec<PerFileIgnore>,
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
