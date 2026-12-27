use crate::registry::Rule;
use ruff_text_size::TextSize;
use stuff_stata_index::Indexer;

fn noqa_suffix(text: &str) -> Option<&str> {
    let (marker, suffix) = text.trim_start().split_at_checked("noqa".len())?;
    if marker.eq_ignore_ascii_case("noqa")
        && (suffix.is_empty() || suffix.starts_with(':') || suffix.starts_with(char::is_whitespace))
    {
        Some(suffix.trim_start())
    } else {
        None
    }
}

/// A star token owns the entire line. Stop at the first directive so later
/// slashes in its explanation (including URLs) cannot replace it.
fn star_noqa_suffix(body: &str) -> Option<&str> {
    if let Some(suffix) = noqa_suffix(body) {
        return Some(suffix);
    }
    body.match_indices("//")
        .filter(|(index, _)| body[..*index].ends_with(char::is_whitespace))
        .find_map(|(index, marker)| noqa_suffix(&body[index + marker.len()..]))
}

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
        let comment = &source[range];
        let suffix = if let Some(text) = comment.strip_prefix("//") {
            noqa_suffix(text)
        } else if rule == Rule::StarComment && range.start() == offset {
            star_noqa_suffix(&comment[1..])
        } else {
            continue;
        };
        let Some(suffix) = suffix else {
            continue;
        };
        let Some(codes) = suffix.strip_prefix(':') else {
            return true;
        };
        return codes
            .split([',', ' ', '\t'])
            .take_while(|code| !matches!(*code, "--" | "//"))
            .any(|code| code == rule.noqa_code());
    }
    false
}
