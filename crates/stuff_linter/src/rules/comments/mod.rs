pub(crate) mod rules;

#[cfg(test)]
mod tests {
    use crate::{
        linter::{lint_fix, lint_only},
        message::Diagnostic,
        registry::Rule,
        settings::{LinterSettings, flags::Noqa, types::UnsafeFixes},
    };
    use std::path::Path;

    #[test]
    fn invalid_source_keeps_token_reports_without_fixes() {
        let source = "* audit\n* suppressed // noqa: C001\nsum x\nif 1 {\n";
        let result = lint_fix(
            Path::new("-"),
            Noqa::Enabled,
            UnsafeFixes::Enabled,
            &LinterSettings::default(),
            source,
        )
        .unwrap();
        assert_eq!(result.transformed, source);
        assert!(result.fixed.is_empty());
        assert!(result.result.has_invalid_syntax());
        let diagnostics = result.result.diagnostics;
        assert_eq!(diagnostics.len(), 2);
        assert_eq!(diagnostics[0].code(), "C001");
        assert!(diagnostics[0].fix.is_none());
        assert_eq!(diagnostics[1].code(), "invalid-syntax");
    }

    #[test]
    fn star_comment_suppression_with_explanations() {
        let settings = LinterSettings::for_rule(Rule::StarComment);
        for (source, suppressed) in [
            ("* keep // noqa: C001 -- https://example.com", true),
            ("* keep // noqa: C001 // explanation", true),
            ("* noqa: C001 // explanation", true),
            ("* keep // note // NOQA -- see https://example.com", true),
            ("* λ\t//noqa: ABR001, C001 // note", true),
            ("* keep // noqa: ABR001 // C001", false),
            ("* keep // noqa: ABR001 -- see C001", false),
            ("* keep // noqax: C001", false),
            ("* keep// noqa: C001", false),
            ("* https://noqa: C001", false),
            ("* \"a // noqa: C001 \"", false),
            ("* `\"a \" // noqa: C001 \"'", false),
            ("* /* nested /* // noqa: C001 */ */", false),
            ("* /* // noqa: ABR001 */ // noqa: C001", true),
        ] {
            let fixed = lint_fix(
                Path::new("-"),
                Noqa::Enabled,
                UnsafeFixes::Hint,
                &settings,
                source,
            )
            .unwrap();
            let expected = if suppressed {
                source.to_owned()
            } else {
                source.replacen('*', "//", 1)
            };
            assert_eq!(fixed.transformed, expected, "{source}");
        }
    }

    #[test]
    fn star_comments_follow_the_lexer_delimiter() {
        let settings = LinterSettings::for_rule(Rule::StarComment);
        for reset in [
            "#delimit cr ;",
            "#delimit cr\t;",
            "#delimit cr /* c */ ;",
            "#delimit /* a */ cr /* b */ ;",
        ] {
            let source = format!("#delimit /* cr */ ;\n* keep;\n{reset}\n* change\n");
            let result = lint_only(Path::new("-"), &settings, Noqa::Enabled, &source);
            let [diagnostic] = result.diagnostics.as_slice() else {
                panic!("{source}");
            };
            assert_eq!(diagnostic.code(), "C001");
            assert_eq!(
                diagnostic.range.start().to_usize(),
                source.find("* change").unwrap()
            );
            let fixed = lint_fix(
                Path::new("-"),
                Noqa::Enabled,
                UnsafeFixes::Hint,
                &settings,
                &source,
            )
            .unwrap();
            assert_eq!(fixed.transformed, source.replace("* change", "// change"));
        }
    }

    #[test]
    fn invalid_directives_preserve_the_star_comment_delimiter() {
        let settings = LinterSettings::for_rule(Rule::StarComment);
        for (source, expected) in [
            (
                "#delimit ;\n#delimit cr foo\n* keep;\n",
                &["invalid-syntax"][..],
            ),
            ("#delimit foo\n* report\n", &["invalid-syntax", "C001"][..]),
        ] {
            let result = lint_only(Path::new("-"), &settings, Noqa::Enabled, source);
            let codes: Vec<_> = result.diagnostics.iter().map(Diagnostic::code).collect();
            assert_eq!(codes, expected, "{source}");
        }
    }

    #[test]
    fn star_comment_skips_section_fences() {
        let settings = LinterSettings::for_rule(Rule::StarComment);
        let source = concat!(
            "*******************\n*  -----------\n\t*\t══ \t\n***\n",
            "***A\n    *** Heading\n*******GLOBAL\n***** Table 3***\n",
            "********************************DEFINE GLOBALS********************************\n",
        );
        let result = lint_only(Path::new("-"), &settings, Noqa::Enabled, source);
        assert!(result.diagnostics.is_empty());
        let fixed = lint_fix(
            Path::new("-"),
            Noqa::Enabled,
            UnsafeFixes::Hint,
            &settings,
            "***\n*FIGURE 1\n** Heading\n* ** Heading\n**\n*\n* x\n* --=\n",
        )
        .unwrap();
        assert_eq!(
            fixed.transformed,
            "***\n// FIGURE 1\n// * Heading\n// ** Heading\n// *\n//\n// x\n// --=\n"
        );
    }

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
