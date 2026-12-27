#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    AbbreviatedCommand,
    AbbreviatedOption,
    AbbreviatedWeight,
    StarComment,
}

impl Rule {
    pub const ALL: &[Self] = &[
        Self::AbbreviatedCommand,
        Self::AbbreviatedOption,
        Self::AbbreviatedWeight,
        Self::StarComment,
    ];

    #[must_use]
    pub const fn noqa_code(self) -> &'static str {
        match self {
            Self::AbbreviatedCommand => "ABR001",
            Self::AbbreviatedOption => "ABR002",
            Self::AbbreviatedWeight => "ABR003",
            Self::StarComment => "C001",
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::AbbreviatedCommand => "abbreviated-command",
            Self::AbbreviatedOption => "abbreviated-option",
            Self::AbbreviatedWeight => "abbreviated-weight",
            Self::StarComment => "star-comment",
        }
    }
}
