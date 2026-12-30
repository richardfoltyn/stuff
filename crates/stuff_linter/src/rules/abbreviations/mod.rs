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
    fn protected_prefixes_invalidate_program_bindings() {
        for statement in [
            "xi: mata: x = 1",
            "xi: mata {\nx = 1\n}",
            "xi: python: print(1)",
            "xi: input x\n1\nend",
            "xi: _byobs {\nupdate x = 1\n}",
            "frame `a': mata: x = 1",
            "qui/*c*/etly mata: x = 1",
            "if `x'y xi: input x\n1\nend",
        ] {
            let source = format!(
                "program define xi\nprogram drop myprog\nend\nprogram define myprog\nsyntax [, Detail]\nend\nquietly mata: x = 1\nmyprog, d\n{statement}\nmyprog, d\n"
            );
            let fixed = lint_fix(
                Path::new("-"),
                Noqa::Enabled,
                UnsafeFixes::Hint,
                &LinterSettings::default(),
                &source,
            )
            .unwrap();
            assert!(fixed.result.diagnostics.is_empty(), "{statement}");
            assert_eq!(
                fixed.transformed,
                source.replacen("myprog, d", "myprog, detail", 1)
            );
        }
    }

    #[test]
    fn protected_prefixes_expand_without_editing_the_body() {
        for (prefix, expansion, statement) in [
            ("qui", "quietly", "input name\nqui\nend"),
            ("qui", "quietly", "if 1 input name\nqui\nend"),
            ("cap", "capture", "mata: cap = 1"),
            ("cap", "capture", "if 1 mata: cap = 1"),
            ("noi", "noisily", "python: print('noi')"),
            ("bys x:", "bysort x:", "mata {\nbys = 1\n}"),
            ("qui", "quietly", "_byobs {\nupdate qui = 1\n}"),
            ("qui", "quietly", "if `x'y cap input x\n1\nend"),
        ] {
            let source = format!("{prefix} {statement}\n");
            let fixed = lint_fix(
                Path::new("-"),
                Noqa::Enabled,
                UnsafeFixes::Hint,
                &LinterSettings::default(),
                &source,
            )
            .unwrap();
            assert_eq!(fixed.transformed, format!("{expansion} {statement}\n"));
            assert!(fixed.result.diagnostics.is_empty());
        }
    }

    #[test]
    fn abbreviated_command_after_mata_under_semicolon_delimiters() {
        let source = "#delimit ;\nmata:;\nx = 1\nend\ngen x=1;\n";
        let result = lint_only(
            Path::new("-"),
            &LinterSettings::default(),
            Noqa::Enabled,
            source,
        );
        let [diagnostic] = result.diagnostics.as_slice() else {
            panic!("{:?}", result.diagnostics)
        };
        assert_eq!(diagnostic.code(), "ABR001");
        assert_eq!(&source[diagnostic.range], "gen");
    }

    #[test]
    fn block_comments_inside_identifiers_protect_the_complete_name() {
        let source = r#"sum/*note*/marize x, d/*note*/etail
sum/* first *//* second */marize x, d
summarize x, d/* outer /* nested */
*/etail
qui/*note*/etly sum x, d
loc/*note*/al name reg
label var/*note*/iable x "name"
reg/*suffix*/`suffix' y x [pw=w], nocons
summarize x, `start'/*note*/d
syntax [pw/*note*/eight]
program de/*note*/fine demo
    syntax [, D/*note*/etail]
end
demo, d
program define re/*note*/g
    display "`0'"
end
reg y x [pw=w], nocons
"#;
        let result = lint_only(
            Path::new("-"),
            &LinterSettings::default(),
            Noqa::Enabled,
            source,
        );
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    }

    #[test]
    fn whitespace_around_block_comments_still_separates_names() {
        let source = "qui/*a*/ sum /*b*/x, /*c*/d\nsyntax [aw /*d*/pw]\n";
        let fixed = lint_fix(
            Path::new("-"),
            Noqa::Enabled,
            UnsafeFixes::Hint,
            &LinterSettings::default(),
            source,
        )
        .unwrap();
        assert_eq!(
            fixed.transformed,
            "quietly/*a*/ summarize /*b*/x, /*c*/detail\nsyntax [aweight /*d*/pweight]\n"
        );
    }

    #[test]
    fn observable_command_spelling_requires_unsafe_fixes() {
        let settings = LinterSettings::for_rule(Rule::AbbreviatedWeight);
        let path = Path::new("estimates.do");
        for read in [
            "assert strpos(e(cmdline), \"[pw=\") > 0",
            "assert strpos(e(cmd/*x*/line), \"[pw=\") > 0",
            "local text `e(cmd/*x*/line)'",
            "local text `=e(cmd/* /*)*/ */line)'",
            r#"local s `=length(`"a " b"') + length(e(cmd/*c*/line))'"#,
            "local text `: di e(cmd/*c*/line)'",
            "local text ${g`=length(e(cmd/*c*/line))'}",
            "local text `=e/*c*/(cmdline)'",
            "display \"`: di e(cmdline)'\"",
            "display `\"`: di r(cmdline)'\"'",
            "display \"`: di e(`field')'\"",
            "local text = e( cmdline )",
            "local text = e( ///\n    cmdline)",
            "local text `=e( ///\n    cmdline)'",
            "local text ${g`=length(e( ///\n    cmdline))'}",
            "local text `: display r( /// note )\n    cmdline)'",
            "display \"`e(cmdline)'\"",
            "local text `r(cmdline)'",
            "local field cmdline\nassert strpos(e(`field'), \"[pw=\") > 0",
            "display \"`e(`field')'\"",
            "local text `r(`field')'",
            "display e(${field})",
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
    fn computed_result_reads_only_exempt_stripped_prefixes() {
        let settings = LinterSettings::for_rule(Rule::AbbreviatedCommand);
        for (prefix, safe, full) in [
            ("qui", "quietly", "quietly"),
            ("cap qui", "capture quietly", "capture quietly"),
            (
                "version 18: qui",
                "version 18: quietly",
                "version 18: quietly",
            ),
            ("jackknife: qui", "jackknife: qui", "jackknife: quietly"),
            (
                "bootstrap, reps(5): cap",
                "bootstrap, reps(5): cap",
                "bootstrap, reps(5): capture",
            ),
            (
                "bootstrap, reps(5): noi",
                "bootstrap, reps(5): noi",
                "bootstrap, reps(5): noisily",
            ),
            ("svy: qui", "svy: qui", "svy: quietly"),
            (
                "cap jackknife: noi qui",
                "capture jackknife: noi qui",
                "capture jackknife: noisily quietly",
            ),
        ] {
            let read = "local field cmdline\ndisplay e(`field')\n";
            let source = format!("{prefix} reg y x\n{read}");
            let fix =
                |mode| lint_fix(Path::new("-"), Noqa::Enabled, mode, &settings, &source).unwrap();
            assert_eq!(
                fix(UnsafeFixes::Hint).transformed,
                format!("{safe} reg y x\n{read}")
            );
            assert_eq!(
                fix(UnsafeFixes::Enabled).transformed,
                format!("{full} regress y x\n{read}")
            );
        }
    }

    #[test]
    fn declarations_and_unobserved_calls_remain_fixable() {
        let source = r#"syntax [pw]
display e(cmdline)
regress y x [pw=w] // e(cmdline)
display "e(cmdline)"
display "e(`field')"
display "`e(wexp)'"
display e(other`field')
"#;
        let fixed = lint_fix(
            Path::new("-"),
            Noqa::Enabled,
            UnsafeFixes::Hint,
            &LinterSettings::for_rule(Rule::AbbreviatedWeight),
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
            &LinterSettings::for_rule(Rule::AbbreviatedWeight),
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
        let settings = LinterSettings::for_rule(Rule::AbbreviatedWeight);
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
            &LinterSettings::for_rule(Rule::AbbreviatedWeight),
            source,
        )
        .unwrap();
        assert_eq!(fixed.transformed, expected);
        assert!(fixed.result.diagnostics.is_empty());
    }
    #[test]
    fn command_and_option_expansions() {
        for (rule, source, expected) in [
            (
                Rule::AbbreviatedCommand,
                include_str!("../../../resources/test/fixtures/abbreviations/ABR001.do"),
                include_str!("../../../resources/test/fixtures/abbreviations/ABR001.fixed.do"),
            ),
            (
                Rule::AbbreviatedOption,
                include_str!("../../../resources/test/fixtures/abbreviations/ABR002.do"),
                include_str!("../../../resources/test/fixtures/abbreviations/ABR002.fixed.do"),
            ),
        ] {
            let settings = LinterSettings::for_rule(rule);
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
            let fixed = fix(source);
            assert_eq!(fixed.transformed, expected);
            assert!(fixed.result.diagnostics.is_empty());
            assert!(fix(expected).fixed.is_empty());
        }
    }

    #[test]
    fn regress_beta_requires_exact_spelling() {
        let settings = LinterSettings::for_rule(Rule::AbbreviatedOption);
        for command in [
            "regress,",
            "regress y x,",
            "regress y x, vce(cluster g1 g2)",
            "regress y x, vce(hc2 g1)",
            "regress y x, vce(hc2, dfadjust)",
            "regress y x, vce(hc3, hansen)",
            "regress y x, vce(hac nw 1)",
            "regress y x, dfci",
            "regress y x, dfpvalues",
        ] {
            for option in ["b", "be", "bet"] {
                let source = format!("{command} {option}\n");
                let result = lint_only(Path::new("-"), &settings, Noqa::Enabled, &source);
                assert!(result.diagnostics.is_empty(), "{source}");
            }
        }
    }

    #[test]
    fn command_text() {
        let source = include_str!("../../../resources/test/fixtures/abbreviations/unsafe.do");
        let expected =
            include_str!("../../../resources/test/fixtures/abbreviations/unsafe.fixed.do");
        let settings = LinterSettings::default();
        let fix = |mode| lint_fix(Path::new("-"), Noqa::Enabled, mode, &settings, source).unwrap();
        let safe = fix(UnsafeFixes::Hint);
        assert_eq!(
            safe.transformed,
            source
                .replace("* metadata", "// metadata")
                .replace("syntax [pw]", "syntax [pweight]")
        );
        assert_eq!(safe.result.diagnostics.len(), 5);
        assert_eq!(fix(UnsafeFixes::Enabled).transformed, expected);
    }

    #[test]
    fn shadowed_aliases_and_targets() {
        let source = r#"program define regress
    display "`0'"
end
program define d
    display "`0'"
end
program define sum
    syntax [, Detail]
end
reg y x [pw=w], nocons
regr y x [pw=w], l(90)
d income, s
sum reg [aw=w], d
"#;
        let result = lint_fix(
            Path::new("-"),
            Noqa::Enabled,
            UnsafeFixes::Enabled,
            &LinterSettings::default(),
            source,
        )
        .unwrap();
        assert_eq!(result.transformed, source);
        assert!(result.result.diagnostics.is_empty());
    }

    #[test]
    fn plugin_handles_shadow_abbreviations() {
        let result = lint_fix(
            Path::new("-"),
            Noqa::Enabled,
            UnsafeFixes::Hint,
            &LinterSettings::default(),
            "program reg, plugin\nreg y x [pw=w], nocons\nsum y\n",
        )
        .unwrap();
        assert_eq!(
            result.transformed,
            "program reg, plugin\nreg y x [pw=w], nocons\nsummarize y\n"
        );
    }

    #[test]
    fn stored_program_can_observe_a_later_call() {
        let source = "program define inspect_result\ndisplay e(cmdline)\nend\nreg y x [pw=w], nocons\ninspect_result\n";
        let result = lint_fix(
            Path::new("-"),
            Noqa::Enabled,
            UnsafeFixes::Hint,
            &LinterSettings::default(),
            source,
        )
        .unwrap();
        assert_eq!(result.transformed, source);
        assert_eq!(result.result.diagnostics.len(), 3);
    }

    #[test]
    fn local_options_require_a_live_unconditional_declaration() {
        let definition = "program define tabstat\nsyntax varlist [, Summary(string)]\nend\n";
        let call = "tabstat mpg, s(mean)\n";
        let full = "tabstat mpg, summary(mean)\n";
        let settings = LinterSettings::for_rule(Rule::AbbreviatedOption);
        let fixed = |source: &str| {
            lint_fix(
                Path::new("-"),
                Noqa::Enabled,
                UnsafeFixes::Enabled,
                &settings,
                source,
            )
            .unwrap()
            .transformed
            .into_owned()
        };
        for invalidation in [
            "clear programs",
            "clear all",
            "program drop tabstat",
            "cap prog drop _all",
            "cl/*split*/ear programs",
            "pr/*split*/ogram drop tabstat",
            "program drop `which'",
            "if 1 clear programs",
            "if 0 {\nprogram drop tabstat\n}",
        ] {
            let source = format!(
                "{call}capture program drop tabstat\n{definition}{call}{invalidation}\n{call}"
            );
            assert_eq!(
                fixed(&source),
                format!(
                    "{call}capture program drop tabstat\n{definition}{full}{invalidation}\n{call}"
                )
            );
        }
        for source in [
            format!("if 0 {{\n{definition}}}\n{call}"),
            format!("capture {definition}{call}"),
            format!("if 1 {definition}{call}"),
            format!("{definition}program define wrapper\n{call}end\nclear programs\nwrapper\n"),
        ] {
            assert_eq!(fixed(&source), source);
        }
        let unaffected = format!("{definition}clear\nprogram drop other\n{call}");
        assert_eq!(fixed(&unaffected), unaffected.replace(call, full));
    }

    #[test]
    fn local_option_expansions_preserve_the_selected_binding() {
        for (options, call, expected) in [
            ("FOObar Foo", "fo", "fo"),
            ("FOObar Foo", "foo", "foo"),
            ("Foo FOObar", "fo", "fo"),
            ("Foo FOObar", "foo", "foo"),
            ("FOObar NOFoo", "nofo", "nofo"),
            ("FOObar noFoo", "nofo", "nofo"),
            ("FOObar(integer 1) Foo", "fo", "foo"),
            ("FOObar(integer 1) Foo", "foo", "foo"),
            ("FOObar(integer 1) Foo", "foo(2)", "foobar(2)"),
            ("FOObar Foo(integer 1)", "fo(2)", "foo(2)"),
            ("FOObar Foo(integer 1)", "foo(2)", "foo(2)"),
            ("noDetail Data", "d", "d"),
            ("Data noDetail", "d", "d"),
            ("noDetail Data", "da", "data"),
            ("noDetail Data", "det", "detail"),
            ("noDetail Data", "nod", "nod"),
            ("noDetail Data", "node", "nodetail"),
            ("noDetail Data", "data", "data"),
            ("nodetail DETail2", "detail", "detail"),
            ("nodetail DETail2", "detail2", "detail2"),
            ("nodetail DETail2", "nodetail", "nodetail"),
            ("noDETAIL", "det", "det"),
            ("Detail", "nod", "nodetail"),
            ("detail", "nod", "nod"),
            ("DETAIL", "nod", "nod"),
            ("NOdetail", "no", "nodetail"),
            ("NOFoo", "nof", "nofoo"),
            ("NOfoo", "nono", "nonofoo"),
            ("Nono", "n", "n"),
            ("Nono", "no", "no"),
            ("Nono", "non", "non"),
            ("Nono", "nono", "nono"),
            ("Nono", "nonon", "nonono"),
            ("Opt(integer 1)", "noo(2)", "noo(2)"),
            ("no Data", "d", "d"),
            ("noOpt(integer 1)", "noo(2)", "noo(2)"),
        ] {
            let program = format!("program define demo\nsyntax [, {options}]\nend\n");
            let source = format!("{program}demo, {call}\n");
            let fixed = lint_fix(
                Path::new("-"),
                Noqa::Enabled,
                UnsafeFixes::Hint,
                &LinterSettings::default(),
                &source,
            )
            .unwrap();
            assert_eq!(fixed.transformed, format!("{program}demo, {expected}\n"));
            assert!(fixed.result.diagnostics.is_empty(), "{source}");
        }
    }

    #[test]
    fn ambiguous_bindings() {
        for source in [
            "program define demo\nsyntax [, Detail]\nsyntax [, Density]\nend\ndemo, d\n",
            "program define demo\nsyntax [, Detail]\nend\nprogram drop demo\ndemo, d\n",
            "program define demo\nsyntax [, Detail]\ndisplay \"`: copy local 0'\"\nend\ndemo, d\n",
            "program define qui\ndisplay \"`0'\"\nend\nqui reg y x [pw=w], nocons\n",
            "version `v': qui sum reg, d\nqui `command' x, d\n",
            "local cmd sum\n`cmd' x, d\nsum`suffix' x, d\n",
        ] {
            let result = lint_only(
                Path::new("-"),
                &LinterSettings::default(),
                Noqa::Enabled,
                source,
            );
            assert_eq!(
                result.diagnostics.len(),
                0,
                "{source} {:?}",
                result.diagnostics
            );
        }
    }
}
