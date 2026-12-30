use lsp_types::{Position, Range, TextDocumentContentChangePartial};
use proptest::{prelude::*, test_runner::RngSeed};
use stuff_server::{PositionEncoding, TextDocument};

// Compute positions independently of the server's line index.
fn position(prefix: &str, encoding: PositionEncoding) -> Position {
    let line = prefix.matches('\n').count();
    let tail = prefix.rsplit('\n').next().unwrap();
    let column = match encoding {
        PositionEncoding::UTF8 => tail.len(),
        PositionEncoding::UTF16 => tail.encode_utf16().count(),
        PositionEncoding::UTF32 => tail.chars().count(),
    };
    Position::new(line.try_into().unwrap(), column.try_into().unwrap())
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: RngSeed::Fixed(46002), failure_persistence: None, ..ProptestConfig::default()
    })]

    #[test]
    fn apply_changes_matches_string_edits(
        edits in prop::collection::vec((any::<usize>(), any::<usize>(), "[ab🐦é\\n]{0,8}"), 1..30)
    ) {
        for encoding in [PositionEncoding::UTF8, PositionEncoding::UTF16, PositionEncoding::UTF32] {
            let mut model = String::from("abc\n你好\n");
            let mut document = TextDocument::new(model.clone(), 0);
            for (version, (a, b, text)) in (1..).zip(&edits) {
                let bytes: Vec<_> = model.char_indices().map(|(i, _)| i).chain([model.len()]).collect();
                let left = bytes[a % bytes.len()];
                let right = bytes[b % bytes.len()];
                let (start, end) = (left.min(right), left.max(right));
                let range = Range::new(position(&model[..start], encoding), position(&model[..end], encoding));
                let change = TextDocumentContentChangePartial::new(range, None, text.clone());
                model.replace_range(start..end, text);
                document.apply_changes(vec![change.into()], version, encoding).unwrap();
                prop_assert_eq!(document.contents(), model.as_str());
            }
        }
    }
}
