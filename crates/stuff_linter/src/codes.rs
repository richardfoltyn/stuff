use crate::{
    FixAvailability, Violation,
    registry::Linter,
    rules::{
        abbreviations::rules::{AbbreviatedCommand, AbbreviatedOption, AbbreviatedWeight},
        comments::rules::StarComment,
    },
};

pub(crate) struct Metadata {
    code: &'static str,
    name: &'static str,
    pub(crate) linter: Linter,
    pub(crate) message_formats: &'static [&'static str],
    pub(crate) fix_availability: FixAvailability,
    pub(crate) explanation: &'static str,
}

impl Metadata {
    const fn new<V: Violation>(
        code: &'static str,
        name: &'static str,
        linter: Linter,
        explanation: &'static str,
    ) -> Self {
        Self {
            code,
            name,
            linter,
            message_formats: V::MESSAGE_FORMATS,
            fix_availability: V::FIX_AVAILABILITY,
            explanation,
        }
    }
}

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
        self.metadata().code
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        self.metadata().name
    }

    pub(crate) const fn metadata(self) -> Metadata {
        match self {
            Self::AbbreviatedCommand => Metadata::new::<AbbreviatedCommand>(
                "ABR001",
                "abbreviated-command",
                Linter::ABBREVIATIONS,
                "Expand recognized commands, prefixes and subcommands. For example, `qui sum x` becomes `quietly summarize x`. Calls that could refer to a local program are left alone.",
            ),
            Self::AbbreviatedOption => Metadata::new::<AbbreviatedOption>(
                "ABR002",
                "abbreviated-option",
                Linter::ABBREVIATIONS,
                "Spell out recognized option names at call sites. For example, `summarize x, d` becomes `summarize x, detail`. The fix preserves arguments and option declarations.",
            ),
            Self::AbbreviatedWeight => Metadata::new::<AbbreviatedWeight>(
                "ABR003",
                "abbreviated-weight",
                Linter::ABBREVIATIONS,
                "Expand weight types in weight specifications and syntax declarations. For example, `[pw=w]` becomes `[pweight=w]`. Generic weights and subscripts stay unchanged.",
            ),
            Self::StarComment => Metadata::new::<StarComment>(
                "C001",
                "star-comment",
                Linter::COMMENTS,
                "Use `//` for standalone comments. Only single-line stars in newline mode are eligible. Metadata beginning with `*!` is preserved.",
            ),
        }
    }
}
