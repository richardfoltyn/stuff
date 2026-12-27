use crate::registry::Rule;
use ruff_text_size::TextSize;
use stuff_stata_index::Indexer;

/// Match a trailing Stata line comment on the diagnostic's physical line.
/// A quoted marker, block comment or continuation cannot become a directive.
pub(crate) fn rule_is_ignored(
    rule: Rule,
    offset: TextSize,
    source: &str,
    indexer: &Indexer,
) -> bool {
    let comments = indexer.comment_ranges();
    let start = comments.partition_point(|range| range.start() < offset);
    for &range in &comments[start..] {
        if source[offset.to_usize()..range.start().to_usize()].contains(['\r', '\n']) {
            break;
        }
        let Some(text) = source[range].strip_prefix("//") else {
            continue;
        };
        let Some((marker, suffix)) = text.trim_start().split_at_checked("noqa".len()) else {
            continue;
        };
        if !marker.eq_ignore_ascii_case("noqa") {
            continue;
        }
        if let Some(codes) = suffix.trim_start().strip_prefix(':') {
            return codes
                .split([',', ' ', '\t'])
                .take_while(|code| !matches!(*code, "--" | "//"))
                .any(|code| code == rule.noqa_code());
        }
        return suffix.is_empty() || suffix.starts_with(char::is_whitespace);
    }
    false
}
