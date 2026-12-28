//! Exercise the same offline invariants as the seeded property tests.
#[path = "../../crates/stuff/tests/property/checks.rs"]
mod checks;

pub use checks::{FORMAT_OPTIONS, combined, fix_validity, formatter_validity, parse_simple};
