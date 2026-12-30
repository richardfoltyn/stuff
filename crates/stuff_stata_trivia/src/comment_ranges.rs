use ruff_text_size::TextRange;
use std::ops::Deref;

#[derive(Debug, Clone, Default)]
pub struct CommentRanges {
    ranges: Vec<TextRange>,
}

impl CommentRanges {
    /// Index sorted, non-overlapping comments, ignoring empty ranges.
    #[must_use]
    pub fn new(mut ranges: Vec<TextRange>) -> Self {
        ranges.retain(|range| !range.is_empty());
        Self { ranges }
    }

    /// Returns true if the target shares at least one byte with a comment.
    #[must_use]
    pub fn intersects(&self, target: TextRange) -> bool {
        if target.is_empty() {
            return false;
        }
        let start = self.partition_point(|range| range.end() <= target.start());
        self.get(start)
            .is_some_and(|range| range.start() < target.end())
    }

    /// Returns the comments fully contained in the range.
    #[must_use]
    pub fn comments_in_range(&self, range: TextRange) -> &[TextRange] {
        let start = self.partition_point(|comment| comment.start() < range.start());
        let end = self.partition_point(|comment| comment.end() <= range.end());
        &self[start..end.max(start)]
    }
}
impl Deref for CommentRanges {
    type Target = [TextRange];
    fn deref(&self) -> &Self::Target {
        &self.ranges
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ops::Range;

    fn range(bytes: Range<u32>) -> TextRange {
        TextRange::new(bytes.start.into(), bytes.end.into())
    }

    #[test]
    fn empty_comments() {
        for comments in [
            CommentRanges::default(),
            CommentRanges::new(vec![range(15..15)]),
        ] {
            assert!(!comments.intersects(range(10..20)));
            assert_eq!(comments.comments_in_range(range(10..20)), []);
        }
    }

    #[test]
    fn overlap_and_containment() {
        let comments = CommentRanges::new(vec![range(10..20), range(30..40)]);
        for (bytes, intersects, contained) in [
            (0..0, false, 0..0),
            (10..10, false, 0..0),
            (15..15, false, 0..0),
            (20..20, false, 0..0),
            (41..41, false, 0..0),
            (0..10, false, 0..0),
            (20..30, false, 0..0),
            (40..50, false, 0..0),
            (0..11, true, 0..0),
            (15..16, true, 0..0),
            (19..21, true, 0..0),
            (19..31, true, 0..0),
            (10..20, true, 0..1),
            (15..40, true, 1..2),
            (0..50, true, 0..2),
        ] {
            let target = range(bytes);
            assert_eq!(comments.intersects(target), intersects, "{target:?}");
            assert_eq!(
                comments.comments_in_range(target),
                &comments[contained],
                "{target:?}"
            );
        }
    }
}
