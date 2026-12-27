mod comment_ranges;
pub use comment_ranges::CommentRanges;

/// Match a line comment body, excluding the marker. A star conversion
/// must not turn inert text into an active formatting directive.
#[must_use]
pub fn format_directive(body: &str) -> Option<&str> {
    let action = body.trim().strip_prefix("fmt:")?.trim_start();
    matches!(action, "on" | "off" | "skip").then_some(action)
}
