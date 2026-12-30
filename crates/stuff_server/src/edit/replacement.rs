use ruff_text_size::{TextLen, TextRange, TextSize};

#[derive(Debug)]
pub(crate) struct Replacement {
    pub(crate) source_range: TextRange,
    pub(crate) modified_range: TextRange,
}

impl Replacement {
    /// Creates a [`Replacement`] that describes the `source_range` of `source` to replace
    /// with `modified` sliced by `modified_range`.
    pub(crate) fn between(
        source: &str,
        source_line_starts: &[TextSize],
        modified: &str,
        modified_line_starts: &[TextSize],
    ) -> Self {
        let mut source_start = TextSize::default();
        let mut modified_start = TextSize::default();

        for (source_line_start, modified_line_start) in source_line_starts
            .iter()
            .copied()
            .zip(modified_line_starts.iter().copied())
            .skip(1)
        {
            if source[TextRange::new(source_start, source_line_start)]
                != modified[TextRange::new(modified_start, modified_line_start)]
            {
                break;
            }
            source_start = source_line_start;
            modified_start = modified_line_start;
        }

        let mut source_end = source.text_len();
        let mut modified_end = modified.text_len();

        for (source_line_start, modified_line_start) in source_line_starts
            .iter()
            .rev()
            .copied()
            .zip(modified_line_starts.iter().rev().copied())
        {
            if source_line_start < source_start
                || modified_line_start < modified_start
                || source[TextRange::new(source_line_start, source_end)]
                    != modified[TextRange::new(modified_line_start, modified_end)]
            {
                break;
            }
            source_end = source_line_start;
            modified_end = modified_line_start;
        }

        Replacement {
            source_range: TextRange::new(source_start, source_end),
            modified_range: TextRange::new(modified_start, modified_end),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        PositionEncoding,
        edit::{RangeExt, ToRangeExt},
    };
    use proptest::{prelude::*, test_runner::RngSeed};
    use ruff_source_file::LineIndex;

    #[test]
    fn replace_middle_line() {
        let source = "aaaa\nbbbb\ncccc\n";
        let modified = "aaaa\nxxx\ncccc\n";
        let replacement = Replacement::between(
            source,
            LineIndex::from_source_text(source).line_starts(),
            modified,
            LineIndex::from_source_text(modified).line_starts(),
        );
        assert_eq!(
            replacement.source_range,
            TextRange::new(5.into(), 10.into())
        );
        assert_eq!(
            replacement.modified_range,
            TextRange::new(5.into(), 9.into())
        );
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            rng_seed: RngSeed::Fixed(46001), failure_persistence: None, ..ProptestConfig::default()
        })]

        #[test]
        fn replacement_reconstructs_output(source in "[a-zé🐦\\r\\n]{0,80}", modified in "[a-zé🐦\\r\\n]{0,80}") {
            let index = LineIndex::from_source_text(&source);
            let replacement = Replacement::between(
                &source, index.line_starts(), &modified, LineIndex::from_source_text(&modified).line_starts()
            );
            for encoding in [PositionEncoding::UTF8, PositionEncoding::UTF16, PositionEncoding::UTF32] {
                let range = replacement.source_range.to_range(&source, &index, encoding)
                    .to_text_range(&source, &index, encoding).unwrap();
                let mut applied = source.clone();
                applied.replace_range(range.start().to_usize()..range.end().to_usize(), &modified[replacement.modified_range]);
                prop_assert_eq!(&applied, &modified);
            }
        }
    }
}
