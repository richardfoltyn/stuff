use crate::resolve;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    #[default]
    Default,
    Using,
    OneWay,
    TwoWay,
}

/// Select the applicable syntax table *before* resolving a name. For
/// example, "d" on list is display, and "d" on summarize is detail.
/// Only include argument forms with a documented, unambiguous meaning.
#[must_use]
pub fn option(
    command: &str,
    subcommand: Option<&str>,
    variant: Variant,
    name: &str,
    argument: bool,
) -> Option<&'static str> {
    use Variant::{Default, OneWay, TwoWay, Using};
    let entries: &[_] = match (command, variant, argument) {
        ("summarize", Default, false) => &[("detail", 1), ("format", 1), ("meanonly", 4)],
        ("summarize", Default, true) => &[("separator", 3)],
        ("describe", Default, false) => &[
            ("fullnames", 1),
            ("numbers", 1),
            ("short", 1),
            ("simple", 2),
            ("varlist", 4),
        ],
        ("describe", Using, false) => &[("short", 1), ("simple", 2), ("varlist", 4)],
        ("regress", Default, false) => &[
            // Stata 18 and 19 regress.ado pass shorter spellings through
            // without applying beta's display and compatibility checks.
            ("beta", 4),
            ("hascons", 1),
            ("noconstant", 3),
            ("noheader", 4),
            ("notable", 5),
            ("robust", 1),
        ],
        ("regress", Default, true) => &[("cluster", 2), ("depname", 3), ("eform", 2), ("level", 1)],
        ("logit" | "probit", Default, false) => &[("noconstant", 5)],
        ("logit" | "probit" | "mean" | "total", Default, true) => &[("level", 1)],
        ("generate", Default, true) => &[("after", 1), ("before", 1)],
        ("replace", Default, false) => &[("nopromote", 3)],
        ("save", Default, false) => &[("nolabel", 3), ("orphans", 1), ("emptyok", 5)],
        ("correlate", Default, false) => &[
            ("means", 1),
            ("noformat", 3),
            ("covariance", 1),
            ("wrap", 1),
        ],
        ("list", Default, false) => &[
            ("compress", 1),
            ("display", 1),
            ("noheader", 3),
            ("noobs", 3),
            ("nolabel", 3),
            ("table", 1),
        ],
        ("list", Default, true) => &[("abbreviate", 2), ("separator", 3), ("linesize", 4)],
        ("tabulate", OneWay, false) => {
            &[("missing", 1), ("nofreq", 3), ("nolabel", 3), ("plot", 1)]
        }
        ("tabulate", OneWay, true) => &[("generate", 1)],
        ("tabulate", TwoWay, false) => &[
            ("cell", 2),
            ("chi2", 2),
            ("column", 2),
            ("missing", 1),
            ("nofreq", 3),
            ("nolabel", 3),
            ("row", 1),
        ],
        ("label", Default, false) if subcommand == Some("define") => &[("add", 1)],
        _ => return None,
    };
    resolve(name, entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noconstant_abbreviations() {
        let full = "noconstant";
        for (command, shortest) in [("regress", "noc"), ("logit", "nocon"), ("probit", "nocon")] {
            for end in 1..=full.len() {
                let name = &full[..end];
                assert_eq!(
                    option(command, None, Variant::Default, name, false),
                    (end >= shortest.len()).then_some(full),
                    "{command}, {name}"
                );
            }
        }
    }
}
