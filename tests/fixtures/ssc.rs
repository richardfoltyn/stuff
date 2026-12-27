//! Exercise the library APIs against the same reviewed rows as the CLI.
use std::{collections::BTreeMap, fs, path::Path};

pub(crate) fn for_each(mut check: impl FnMut(&str, &str, &toml::Table)) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/ssc");
    let rows: BTreeMap<String, toml::Table> =
        toml::from_str(&fs::read_to_string(dir.join("expectations.toml")).unwrap()).unwrap();
    assert!(!rows.is_empty());
    for (name, row) in rows {
        let source = fs::read_to_string(dir.join(&name)).unwrap();
        check(&name, &source, &row);
    }
}
