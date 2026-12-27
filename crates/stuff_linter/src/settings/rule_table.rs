use crate::registry::{Rule, RuleSet};

#[derive(Debug, Clone, Default, Hash)]
pub struct RuleTable {
    enabled: RuleSet,
    should_fix: RuleSet,
}

impl RuleTable {
    #[must_use]
    pub fn enabled(&self, rule: Rule) -> bool {
        self.enabled.contains(&rule)
    }

    #[must_use]
    pub fn should_fix(&self, rule: Rule) -> bool {
        self.should_fix.contains(&rule)
    }

    pub fn disable(&mut self, rule: Rule) {
        self.enabled.remove(&rule);
        self.should_fix.remove(&rule);
    }

    pub fn enable(&mut self, rule: Rule, should_fix: bool) {
        self.enabled.insert(rule);
        if should_fix {
            self.should_fix.insert(rule);
        } else {
            self.should_fix.remove(&rule);
        }
    }
}
