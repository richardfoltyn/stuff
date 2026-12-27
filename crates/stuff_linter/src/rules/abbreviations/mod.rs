pub(crate) mod rules;

#[cfg(test)]
mod tests {
    use crate::{
        linter::{lint_fix, lint_only},
        registry::Rule,
        settings::{LinterSettings, flags::Noqa, types::UnsafeFixes},
    };
    use ruff_text_size::Ranged;
    use std::path::Path;

    #[test]
    fn abbreviated_weight() {
        let source = include_str!("../../../resources/test/fixtures/abbreviations/ABR003.do");
        let expected =
            include_str!("../../../resources/test/fixtures/abbreviations/ABR003.fixed.do");
        let path = Path::new("ABR003.do");
        let settings = LinterSettings::default();
        let result = lint_only(path, &settings, Noqa::Enabled, source);
        assert!(!result.has_invalid_syntax());
        let snapshot: Vec<_> = result
            .diagnostics
            .iter()
            .map(|d| {
                let fix = d.fix.as_ref().unwrap();
                let [edit] = fix.edits() else { panic!() };
                assert_eq!(edit.range(), d.range());
                assert_eq!(fix.applicability(), ruff_diagnostics::Applicability::Safe);
                (
                    d.code(),
                    d.start().to_usize(),
                    d.end().to_usize(),
                    edit.content().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            snapshot,
            [
                ("ABR003", 80, 82, "aweight"),
                ("ABR003", 97, 99, "fweight"),
                ("ABR003", 100, 102, "iweight"),
                ("ABR003", 103, 105, "pweight"),
            ]
        );
        let fix = |text| lint_fix(path, Noqa::Enabled, UnsafeFixes::Hint, &settings, text).unwrap();
        let fixed = fix(source);
        assert_eq!(fixed.transformed, expected);
        assert_eq!(fixed.fixed[&Rule::AbbreviatedWeight], 4);
        assert!(fixed.result.diagnostics.is_empty());
        assert!(fix(expected).fixed.is_empty());
    }

    #[test]
    fn static_names_only() {
        let source = r#"qui reg y x [pwei=`w'[pw]], opt([aw=x])
if x[pw] > 0 su x [aw=w]
syntax [iw /* pw */ fw/]
syntax [aw`suffix']
syntax [p]
syntax [, Detail noCONStant]
custom x [pw=v]
generate y = x[pw] + A[fw,iw]
display "pw"
* su x [pw=z]
#delimit ;
su x [iw=w]; // noqa: ABR003
su x [fw=w]; // other
#delimit cr
"#;
        let expected = source
            .replace("[pwei=", "[pweight=")
            .replace("[aw=w]", "[aweight=w]")
            .replace("iw /* pw */ fw/", "iweight /* pw */ fweight/")
            .replace("[fw=w]", "[fweight=w]");
        let fixed = lint_fix(
            Path::new("-"),
            Noqa::Enabled,
            UnsafeFixes::Hint,
            &LinterSettings::default(),
            source,
        )
        .unwrap();
        assert_eq!(fixed.transformed, expected);
        assert!(fixed.result.diagnostics.is_empty());
    }
}
