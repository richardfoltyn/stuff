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
}

impl Linter {
    pub const ABBREVIATIONS: Self = Self {
        prefix: "ABR",
        name: "Abbreviations",
    };
    pub const COMMENTS: Self = Self {
        prefix: "C",
        name: "Comments",
    };
    pub const ALL: &[Self] = &[Self::ABBREVIATIONS, Self::COMMENTS];
}

impl Rule {
    #[must_use]
    pub const fn linter(self) -> Linter {
        match self {
            Self::StarComment => Linter::COMMENTS,
            Self::AbbreviatedCommand | Self::AbbreviatedOption | Self::AbbreviatedWeight => {
                Linter::ABBREVIATIONS
            }
        }
    }

    #[must_use]
    pub const fn summary(self) -> &'static str {
        match self {
            Self::StarComment => "Use `//` instead of a leading `*` comment",
            Self::AbbreviatedCommand => {
                "Use `{target}` instead of abbreviated {kind} `{abbreviation}`"
            }
            Self::AbbreviatedOption => {
                "Use `{target}` instead of abbreviated option `{abbreviation}`"
            }
            Self::AbbreviatedWeight => {
                "Use `{target}` instead of abbreviated weight type `{abbreviation}`"
            }
        }
    }

    #[must_use]
    pub const fn explanation(self) -> &'static str {
        match self {
            Self::StarComment => {
                "Use `//` for standalone comments. Only single-line stars in newline mode are eligible. Metadata beginning with `*!` is preserved."
            }
            Self::AbbreviatedCommand => {
                "Expand recognized commands, prefixes and subcommands. For example, `qui sum x` becomes `quietly summarize x`. Calls that could refer to a local program are left alone."
            }
            Self::AbbreviatedOption => {
                "Spell out recognized option names at call sites. For example, `summarize x, d` becomes `summarize x, detail`. The fix preserves arguments and option declarations."
            }
            Self::AbbreviatedWeight => {
                "Expand weight types in weight specifications and syntax declarations. For example, `[pw=w]` becomes `[pweight=w]`. Generic weights and subscripts stay unchanged."
            }
        }
    }
}
