//! A reviewed refusal applies only to the same input bytes at the same path.
//! Unchanged files can be shared across Stata builds. Successful parses never
//! need a baseline entry, including previously refused files that now pass.
use std::{collections::BTreeMap, sync::LazyLock};

type Refusals = BTreeMap<(&'static str, &'static str), &'static str>;

static REFUSALS: LazyLock<Refusals> = LazyLock::new(|| {
    let mut entries = BTreeMap::new();
    for row in include_str!("refusals.tsv").lines() {
        if row.starts_with('#') {
            continue;
        }
        let (path, rest) = row.split_once('\t').expect("missing source digest");
        let (digest, message) = rest.split_once('\t').expect("missing syntax diagnostic");
        assert!(
            entries.insert((path, digest), message).is_none(),
            "duplicate refusal for {path} at {digest}"
        );
    }
    entries
});

pub(super) fn known(path: &str, digest: &str, diagnostic: &str) -> bool {
    REFUSALS.get(&(path, digest)).copied() == Some(diagnostic)
}

#[test]
fn refusal_requires_matching_source_and_diagnostic() {
    for (&(path, digest), &diagnostic) in REFUSALS.iter() {
        assert!(path.starts_with("base/") || path.starts_with("stata/"));
        assert!(
            std::path::Path::new(path).extension().is_some_and(|ext| ext
                .eq_ignore_ascii_case("ado")
                || ext.eq_ignore_ascii_case("do")),
            "{path}"
        );
        assert_eq!(digest.len(), 64, "{path}");
        assert!(digest.bytes().all(|b| b.is_ascii_hexdigit()), "{path}");
        assert!(
            !diagnostic.is_empty() && !diagnostic.contains('\t'),
            "{path}"
        );
    }
    let (&(path, digest), &diagnostic) = REFUSALS.first_key_value().unwrap();
    assert!(known(path, digest, diagnostic));
    assert!(!known("base/new.ado", digest, diagnostic));
    assert!(!known(path, &"0".repeat(64), diagnostic));
    assert!(!known(path, digest, "different diagnostic"));
}
