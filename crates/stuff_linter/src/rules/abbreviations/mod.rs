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
    fn observable_command_spelling_requires_unsafe_fixes() {
        let settings = LinterSettings::default();
        let path = Path::new("estimates.do");
        for read in [
            "assert strpos(e(cmdline), \"[pw=\") > 0",
            "local text = e( cmdline )",
            "local text = e( ///\n    cmdline)",
            "display \"`e(cmdline)'\"",
            "local text `r(cmdline)'",
        ] {
            let source = format!("regress y x [pw=w]\n{read}\n");
            let fix = |mode| lint_fix(path, Noqa::Enabled, mode, &settings, &source).unwrap();
            let safe = fix(UnsafeFixes::Hint);
            assert_eq!(safe.transformed, source);
            assert!(safe.fixed.is_empty());
            let [diagnostic] = safe.result.diagnostics.as_slice() else {
                panic!()
            };
            assert_eq!(
                diagnostic.fix.as_ref().unwrap().applicability(),
                ruff_diagnostics::Applicability::Unsafe
            );
            let forced = fix(UnsafeFixes::Enabled);
            assert_eq!(forced.transformed, source.replace("[pw=w]", "[pweight=w]"));
            assert!(forced.result.diagnostics.is_empty());
        }
    }

    #[test]
    fn declarations_and_unobserved_calls_remain_fixable() {
        let source = r#"syntax [pw]
display e(cmdline)
regress y x [pw=w] // e(cmdline)
display "e(cmdline)"
"#;
        let fixed = lint_fix(
            Path::new("-"),
            Noqa::Enabled,
            UnsafeFixes::Hint,
            &LinterSettings::default(),
            source,
        )
        .unwrap();
        assert_eq!(fixed.transformed, source.replace("[pw", "[pweight"));
    }

    #[test]
    fn local_programs_can_observe_raw_arguments() {
        let source = r#"program define caller
    quietly reg y x [pw=w]
end
program define regress
    display "`0'"
end
regress y x [pw=w]
summarize x [aw=w]
"#;
        let fixed = lint_fix(
            Path::new("-"),
            Noqa::Enabled,
            UnsafeFixes::Enabled,
            &LinterSettings::default(),
            source,
        )
        .unwrap();
        assert_eq!(fixed.transformed, source.replace("[aw=w]", "[aweight=w]"));
    }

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
