pub(crate) mod rules;

#[cfg(test)]
mod tests {
    use crate::{
        linter::{lint_fix, lint_only},
        registry::Rule,
        settings::{LinterSettings, flags::Noqa, types::UnsafeFixes},
    };
    use std::path::Path;

    #[test]
    fn star_comment() {
        let source = include_str!("../../../resources/test/fixtures/comments/C001.do");
        let expected = include_str!("../../../resources/test/fixtures/comments/C001.fixed.do");
        let settings = LinterSettings::for_rule(Rule::StarComment);
        let fix = |text| {
            lint_fix(
                Path::new("-"),
                Noqa::Enabled,
                UnsafeFixes::Hint,
                &settings,
                text,
            )
            .unwrap()
        };
        let diagnostics = lint_only(Path::new("-"), &settings, Noqa::Enabled, source).diagnostics;
        let snapshot: Vec<_> = diagnostics
            .iter()
            .map(|d| {
                let edit = &d.fix.as_ref().unwrap().edits()[0];
                (
                    d.code(),
                    d.range.start().to_usize(),
                    d.range.end().to_usize(),
                    edit.content().unwrap(),
                )
            })
            .collect();
        let last = source.find("*final").unwrap();
        assert_eq!(
            snapshot,
            [
                ("C001", 0, 1, "//"),
                ("C001", 11, 12, "// "),
                ("C001", 18, 19, "//"),
                ("C001", last, last + 1, "// ")
            ]
        );
        let fixed = fix(source);
        assert_eq!(fixed.transformed, expected);
        assert_eq!(fixed.fixed[&Rule::StarComment], 4);
        assert!(fix(expected).fixed.is_empty());
        assert_eq!(
            fix("\u{feff}  *λ\r\n*   text\r\n").transformed,
            "\u{feff}  // λ\r\n//   text\r\n"
        );
    }
}
