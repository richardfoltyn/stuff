use ruff_text_size::TextRange;
use std::ops::Deref;

#[derive(Debug, Clone, Default)]
pub struct CommentRanges {
    ranges: Vec<TextRange>,
}

impl CommentRanges {
    #[must_use]
    pub fn new(ranges: Vec<TextRange>) -> Self {
        Self { ranges }
    }
    #[must_use]
    pub fn intersects(&self, target: TextRange) -> bool {
        let start = self.partition_point(|range| range.end() <= target.start());
        self.get(start)
            .is_some_and(|range| range.start() < target.end())
    }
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
