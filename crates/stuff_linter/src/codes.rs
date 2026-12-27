#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    AbbreviatedWeight,
}

impl Rule {
    pub const ALL: &[Self] = &[Self::AbbreviatedWeight];

    #[must_use]
    pub const fn noqa_code(self) -> &'static str {
        match self {
            Self::AbbreviatedWeight => "ABR003",
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::AbbreviatedWeight => "abbreviated-weight",
        }
    }
}
