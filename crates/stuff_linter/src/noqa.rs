use crate::message::Diagnostic;
use crate::registry::Rule;
use ruff_source_file::{LineIndex, OneIndexed};
use ruff_text_size::{Ranged, TextLen, TextRange, TextSize};
use std::collections::{BTreeMap, BTreeSet};
use stuff_stata_ast::token::{TokenKind, Tokens};
use stuff_stata_index::{Indexer, noqa_suffix};
use stuff_stata_parser::star_comment_tail;

/// Search only the active line comment inside a star token. Stop at the
/// first directive so later slashes in its explanation cannot replace it.
fn star_noqa_suffix(tail: &str) -> Option<&str> {
    tail.match_indices("//")
        .filter(|(index, _)| *index == 0 || tail[..*index].ends_with(char::is_whitespace))
        .find_map(|(index, marker)| noqa_suffix(&tail[index + marker.len()..]))
}

fn star_directive(text: &str) -> Option<&str> {
    let body = text.strip_prefix('*')?;
    if let Some(suffix) = noqa_suffix(body) {
        return Some(suffix);
    }
    if !body.contains("//") {
        return None;
    }
    star_noqa_suffix(star_comment_tail(text)?)
}

fn is_code_separator(c: char) -> bool {
    c == ',' || c.is_whitespace()
}

/// Recognition and insertion must agree on exactly where the explanation
/// starts. In particular, a preserved comment can start with `//note`.
fn code_list(suffix: &str) -> &str {
    let mut end = 0;
    for part in suffix.split_inclusive(is_code_separator) {
        if part.starts_with("//") || part.starts_with("--") {
            break;
        }
        end += part.len();
    }
    &suffix[..end]
}

/// Match a trailing Stata line comment on the diagnostic's physical line.
/// A quoted marker, block comment or continuation cannot become a directive.
pub(crate) fn rule_is_ignored(
    rule: Rule,
    offset: TextSize,
    source: &str,
    indexer: &Indexer,
) -> bool {
    let suffix = if rule == Rule::StarComment {
        let comments = indexer.comment_ranges();
        let start = comments.partition_point(|range| range.start() < offset);
        comments
            .get(start)
            .filter(|r| r.start() == offset)
            .and_then(|&range| star_directive(&source[range]))
    } else {
        indexer.noqa_at(offset).map(|range| &source[range])
    };
    let Some(suffix) = suffix else {
        return false;
    };
    let Some(codes) = suffix.strip_prefix(':') else {
        return true;
    };
    code_list(codes)
        .split(is_code_separator)
        .any(|code| code == rule.noqa_code())
}

/// Plan insertions using actual comment tokens. A continuation already owns
/// the rest of the physical line. A second marker there would have no effect.
fn insertion(
    source: &str,
    tokens: &Tokens,
    line: TextRange,
    codes: &str,
    reason: &str,
) -> Option<(TextSize, String)> {
    let end = line.start() + source[line].trim_end_matches(['\r', '\n']).text_len();
    let first = tokens.partition_point(|token| token.end() <= line.start());
    let last = tokens.partition_point(|token| token.start() < end);
    let spans = &tokens[first..last];
    // In semicolon mode metadata or a protected statement can be followed
    // by more tokens, including a terminator, on this same physical line.
    if spans.iter().any(|token| match token.kind() {
        TokenKind::Continuation | TokenKind::Protected | TokenKind::Directive => true,
        TokenKind::StarComment => {
            codes != Rule::StarComment.noqa_code() || source[token.range()].starts_with("*!")
        }
        _ => token.end() > end,
    }) {
        return None;
    }
    let token = spans.last()?;
    // An accepted line literal would absorb the appended comment.
    if token.is_unclosed_string() {
        return None;
    }
    let text = &source[token.range()];
    let (suffix, separator) = match token.kind() {
        TokenKind::Comment => {
            if text[2..].trim_start().starts_with("fmt:") {
                return None;
            }
            (noqa_suffix(&text[2..]), "--")
        }
        TokenKind::StarComment => {
            let tail = star_comment_tail(text)?;
            if let Some(suffix) = noqa_suffix(&text[1..]) {
                // A bare star directive needs a line comment to make any
                // block or continuation markers in the reason inert.
                (Some(suffix), "//")
            } else {
                (star_noqa_suffix(tail), "--")
            }
        }
        _ => (None, "--"),
    };
    if let Some(existing) = suffix.and_then(|s| s.strip_prefix(':')) {
        // Keep all existing spellings and the explanation, including URLs.
        let existing_codes = code_list(existing);
        let prior = existing_codes.trim_end_matches(is_code_separator);
        let pos = token.end() - existing.text_len() + prior.text_len();
        let sep = if prior.is_empty() { " " } else { ", " };
        let note = if existing_codes.len() == existing.len() && !reason.is_empty() {
            format!(" {separator} {reason}")
        } else {
            String::new()
        };
        let gap = if existing_codes.is_empty() && !existing.is_empty() {
            " "
        } else {
            ""
        };
        return Some((pos, format!("{sep}{codes}{note}{gap}")));
    }
    let reason = if reason.is_empty() {
        String::new()
    } else {
        format!(" -- {reason}")
    };
    if token.kind() == TokenKind::Comment {
        // Retain the entire original comment after the new directive.
        Some((token.start(), format!("// noqa: {codes}{reason}  ")))
    } else {
        Some((end, format!("  // noqa: {codes}{reason}")))
    }
}

pub(crate) fn add_suppression(
    source: &str,
    tokens: &Tokens,
    findings: &[Diagnostic],
    reason: &str,
    index: &LineIndex,
) -> (String, BTreeSet<OneIndexed>, Vec<usize>) {
    let mut groups = BTreeMap::<_, BTreeSet<_>>::new();
    for diagnostic in findings {
        groups
            .entry(index.line_index(diagnostic.start()))
            .or_default()
            .insert(diagnostic.code());
    }
    let mut output = String::with_capacity(source.len());
    let mut cursor = TextSize::default();
    let mut added = BTreeSet::new();
    let mut skipped = Vec::new();
    for (row, codes) in groups {
        let line = TextRange::new(index.line_start(row, source), index.line_end(row, source));
        let codes = codes.into_iter().collect::<Vec<_>>().join(", ");
        if let Some((pos, edit)) = insertion(source, tokens, line, &codes, reason) {
            output.push_str(&source[TextRange::new(cursor, pos)]);
            output.push_str(&edit);
            cursor = pos;
            added.insert(row);
        } else {
            skipped.push(row.get());
        }
    }
    output.push_str(&source[cursor.to_usize()..]);
    (output, added, skipped)
}
