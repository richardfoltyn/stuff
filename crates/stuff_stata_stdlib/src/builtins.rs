use crate::resolve;

/// All intermediate spellings were checked with unabcmd in both releases.
/// The describe, estimates, label and rename families use forwarding ado
/// files. Also check the target for shadowing before editing a wrapper call.
#[must_use]
pub fn command(name: &str) -> Option<&'static str> {
    match name {
        // The regress diagram gives no minimum. These wrappers forward `0'.
        "reg" | "regr" | "regre" | "regres" | "regress" => Some("regress"),
        _ => resolve(
            name,
            &[
                ("correlate", 3),
                ("count", 3),
                ("describe", 1),
                ("display", 2),
                ("ereturn", 4),
                ("estimates", 3),
                ("forvalues", 4),
                ("generate", 1),
                ("global", 2),
                ("label", 2),
                ("list", 1),
                ("local", 3),
                ("matrix", 3),
                ("program", 2),
                ("rename", 3),
                ("return", 3),
                ("save", 2),
                ("scalar", 3),
                ("sort", 2),
                ("summarize", 2),
                ("tabulate", 2),
            ],
        ),
    }
}

#[must_use]
pub fn prefix(name: &str) -> Option<&'static str> {
    resolve(
        name,
        &[
            ("capture", 3),
            ("quietly", 3),
            ("noisily", 1),
            ("bysort", 3),
        ],
    )
}

#[must_use]
pub fn subcommand(command: &str, name: &str) -> Option<&'static str> {
    let entries: &[_] = match command {
        "program" => &[("define", 2), ("dir", 2), ("list", 1)],
        "label" => &[
            ("data", 2),
            ("define", 2),
            ("dir", 2),
            ("list", 1),
            ("variable", 3),
            ("values", 3),
            ("language", 4),
        ],
        "estimates" => &[
            ("describe", 3),
            ("query", 1),
            ("replay", 1),
            ("restore", 3),
            ("selected", 3),
            ("store", 3),
            ("table", 3),
        ],
        "return" | "ereturn" => &[("list", 2), ("local", 3), ("matrix", 3), ("scalar", 3)],
        _ => return None,
    };
    resolve(name, entries)
}

/// The syntax help file gives two-letter minima. Generic weight is untyped.
#[must_use]
pub fn weight(name: &str) -> Option<&'static str> {
    resolve(
        name,
        &[
            ("aweight", 2),
            ("fweight", 2),
            ("iweight", 2),
            ("pweight", 2),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reviewed_spellings() {
        for word in ["d", "de", "describ", "describe"] {
            assert_eq!(command(word), Some("describe"));
        }
        for word in ["rep", "re", "q", "s", "SU", "lo", "br", "reg2"] {
            assert_eq!(command(word), None);
        }
        assert_eq!(subcommand("label", "va"), None);
        assert_eq!(subcommand("label", "var"), Some("variable"));
        assert_eq!(subcommand("estimates", "var"), None);
        for full in ["aweight", "fweight", "iweight", "pweight"] {
            assert_eq!(weight(&full[..1]), None);
            for end in 2..=full.len() {
                assert_eq!(weight(&full[..end]), Some(full));
            }
        }
        assert_eq!(weight("weight"), None);
    }
}
