mod comment_ranges;
pub use comment_ranges::CommentRanges;

/// Match a standalone line comment whose body repeats one character at least twice.
/// The run can introduce a heading if it extends the leading star.
#[must_use]
pub fn is_section_fence(comment: &str) -> bool {
    if comment.starts_with("///") || comment.starts_with("*!") {
        return false;
    }
    let (body, allow_heading) = if let Some(body) = comment.strip_prefix('*') {
        (body, body.starts_with('*'))
    } else if let Some(body) = comment.strip_prefix("//") {
        (body, false)
    } else {
        return false;
    };
    let mut chars = body.trim_matches([' ', '\t']).chars();
    let Some(first) = chars.next() else {
        return false;
    };
    !first.is_whitespace()
        && chars.next() == Some(first)
        && (allow_heading || chars.all(|c| c == first))
}

/// Match a line comment body, excluding the marker. A star conversion
/// must not turn inert text into an active formatting directive.
#[must_use]
pub fn format_directive(body: &str) -> Option<&str> {
    let action = body.trim().strip_prefix("fmt:")?.trim_start();
    matches!(action, "on" | "off" | "skip").then_some(action)
}

/// Return the optional code list and explanation after a complete marker.
#[must_use]
pub fn noqa_suffix(text: &str) -> Option<&str> {
    let (marker, suffix) = text.trim_start().split_at_checked("noqa".len())?;
    if marker.eq_ignore_ascii_case("noqa")
        && (suffix.is_empty() || suffix.starts_with(':') || suffix.starts_with(char::is_whitespace))
    {
        Some(suffix.trim_start())
    } else {
        None
    }
}
