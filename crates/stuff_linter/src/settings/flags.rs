#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Noqa {
    #[default]
    Enabled,
    Disabled,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum FixMode {
    Generate,
    Apply,
    Diff,
}
