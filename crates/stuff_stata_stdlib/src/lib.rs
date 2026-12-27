//! Reviewed intersection of Stata 18 and 19. See `scripts/extract_stata.py`.
//! Every minimum is explicit. Never infer one from the size of the inventory.
pub mod builtins;
pub mod options;

fn resolve(name: &str, entries: &[(&'static str, usize)]) -> Option<&'static str> {
    let mut matches = entries
        .iter()
        .filter(|(full, minimum)| name.len() >= *minimum && full.starts_with(name))
        .map(|&(full, _)| full);
    let first = matches.next()?;
    if first == name || matches.clone().next().is_none() {
        Some(first)
    } else {
        matches.find(|&full| full == name)
    }
}
