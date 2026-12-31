use ruff_formatter::FormatOptions;
use stuff_stata_formatter::{
    StataFormatOptions, format_module_source,
    options::{IndentStyle, IndentWidth, LineWidth, MagicTrailingSemicolon},
};

fn assert_format(source: &str, expected: &str, options: &StataFormatOptions) {
    let output = format_module_source(source, options.clone())
        .unwrap()
        .into_code();
    assert_eq!(output, expected);
    assert_eq!(
        format_module_source(&output, options.clone())
            .unwrap()
            .as_code(),
        expected
    );
}

#[test]
fn blocks() {
    let source = include_str!("../resources/test/fixtures/blocks.do.in");
    let expected = include_str!("../resources/test/fixtures/blocks.do");
    assert_ne!(source, expected);
    assert_format(source, expected, &StataFormatOptions::default());
}

#[test]
fn date_literals_keep_their_internal_spacing() {
    let options = StataFormatOptions::default();
    for call in [
        "d(15JAN2020)",
        "td(1Jan2020)",
        "td(01/01/2020)",
        "tc(01jan2020  12:00:00.5)",
        "tC(01jan2020 12:00:00)",
        "tq(2020Q1)",
        "tm(2020m1)",
        "tw(2020w1)",
        "th(2020h1)",
    ] {
        let source = format!(
            "if {call}>0 count\nelse if ({call}>0) count\ngenerate x={call}\ntwoway (function y={call})\n"
        );
        let expected = source.replace('>', " > ").replace('=', " = ");
        assert_format(&source, &expected, &options);
    }
}

#[test]
fn conditional_programs_update_the_file_delimiter() {
    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(36).unwrap());
    for head in ["if 1", "else", "if 1 if 2"] {
        let expected = format!(
            "#delimit ;\n{head} program define p;\n    #delimit cr\n    gen x = 1\nend\ngen y = var_00 + var_01 + var_02 ///\n    + var_03 + var_04\n"
        );
        let input = expected.replace(" ///\n    ", " ").replace("x = 1", "x=1");
        assert_format(&input, &expected, &options);

        let expected =
            format!("{head} program define p\n    #delimit ;\n    gen x = 1;\nend;\n* trailing");
        assert_format(&expected.replace("x = 1", "x=1"), &expected, &options);
    }
}

#[test]
fn conditional_program_headers() {
    let options = StataFormatOptions::default();
    assert_format(
        "if x==1 program   define  p\ngen x=1\nend\n",
        "if x == 1 program define p\n    gen x = 1\nend\n",
        &options,
    );
    assert_format(
        "if 1 program p,  plugin\n",
        "if 1 program p,  plugin\n",
        &options,
    );
    for (name, prefix) in [
        ("xi", "if 1 xi:"),
        ("xi", "xi: if x==1"),
        ("program", "if 1"),
    ] {
        let expected = format!(
            "program define {name}\nend\n{prefix} program   define  p\n    gen x = 1\nend\n"
        );
        assert_format(&expected.replace("x = 1", "x=1"), &expected, &options);
    }
}

#[test]
fn plugin_handles_preserve_paths_and_enclosing_blocks() {
    let header = r#"capture program `handle',  plugin using("`dir'`file'")"#;
    assert_format(
        &format!("program define demo\nif 1 {{\n{header}\nlocal rc = _rc\n}}\nend\n"),
        &format!(
            "program define demo\n    if 1 {{\n        {header}\n        local rc = _rc\n    }}\nend\n"
        ),
        &StataFormatOptions::default(),
    );
}

#[test]
fn line_literals_preserve_text_and_statement_boundaries() {
    let source = r#"program define demo
version `required_version': qui
display as error "missing value
local title : display "`title'
local names e(names)"
return local labels ""`labels'"
generate x=1
end
"#;
    let expected = r#"program define demo
    version `required_version': qui
    display as error "missing value
    local title : display "`title'
    local names e(names)"
    return local labels ""`labels'"
    generate x = 1
end
"#;
    assert_format(source, expected, &StataFormatOptions::default());
}

#[test]
fn semicolon_delimited_mata_blocks_preserve_embedded_code() {
    let source = "#delimit ;\nmata {\n x=1;\n   y=2;\n};\nquietly m {\n if (1) {\n  gen=42;\n }\n x=2\n}\ngenerate z=1;\n#delimit cr\n";
    assert_format(
        source,
        &source.replace("z=1", "z = 1"),
        &StataFormatOptions::default(),
    );
}

#[test]
fn unbraced_mata_ends_before_the_next_stata_statement() {
    for end in ["end", "end mata", "end;", "end mata;"] {
        let source = format!("#delimit ;\nmata:;\n y=1\n{end}\ngen x=1;\n#delimit cr\n");
        assert_format(
            &source,
            &source.replace("x=1", "x = 1"),
            &StataFormatOptions::default(),
        );
    }
}

#[test]
fn closing_mata_fmt_skip_leaves_the_header_eligible_for_formatting() {
    let options = StataFormatOptions::default();
    for end in ["};", "}"] {
        let source = format!("#delimit ;\n  mata {{\n    x=1;\n{end} // fmt: skip\n#delimit cr\n");
        assert_format(&source, &source.replace("  mata", "mata"), &options);
    }
}

#[test]
fn inline_languages_keep_continuations_verbatim() {
    let source = r#"python: x = len('a') + ///
    len('"')
python: x = 1 + ///
    2
python: ///
    x = '"'
python: x = 1 # comment ///
    "unclosed
python: x = 5  // 2
python: x = 5//2
mata: ///
    x = "a" // comment
mata: ///
    /* comment */
x = 1
end
mata: // comment
x = 1
end
"#;
    assert_format(source, source, &StataFormatOptions::default());
}

#[test]
fn comments_in_delimiter_directives() {
    let source = "# /* c */ delimit ;\ncount;\n#delimit cr /* c */ ;\ncount\n\
                  #delimit /* c */ ;\ncount;\n#delimit /* c */ cr\ncount\n\
                  #delimit /* c */\ncount;\n#delimit cr ;\ncount\n";
    assert_format(source, source, &StataFormatOptions::default());
}

#[test]
fn multiline_macro_references_preserve_their_contents() {
    let source = r#"if 1 {
    local x = `= 1 /* it's "x */ + 2'
    display ${a/*}
*/bc}
    display `a ///
'
    display ${a ///
}
}
#delimit ;
display `= 1 // comment with '
  + 2';
display ${a
};
#delimit cr
"#;
    assert_format(source, source, &StataFormatOptions::default());
}

#[test]
fn continued_star_comment_preserves_eof_bytes() {
    let options = StataFormatOptions::default();
    for comment in [
        "* note ///",
        "* ///",
        "* note /// with annotation  ",
        "* line 1 ///\n* line 2 ///",
    ] {
        assert_format(comment, comment, &options);
    }
    for ending in ["\n", "\r\n", "\r"] {
        let terminated = format!("* note ///{ending}");
        assert_format(&terminated, &terminated, &options);
        for comment in ["* note ///", &terminated] {
            assert_format(
                &format!("gen x=1{ending}{comment}"),
                &format!("gen x = 1{ending}{comment}"),
                &options,
            );
        }
    }
    for ordinary in [
        "* \"/// \"",
        "* \" ///\"",
        "* `\"a \" ///\"'",
        "* note///",
        "* note //",
        "* note // ///",
        "* note /* /// */",
        "* line 1 ///\n* line 2",
    ] {
        assert_format(ordinary, &format!("{ordinary}\n"), &options);
    }
}

#[test]
fn standalone_block_comment_preserves_eof_bytes() {
    for tail in [
        "/* disabled\r\n* old\r\ngen x=\r\n\r\n",
        "/* disabled\ngen x=  ",
        "/* disabled /* nested */",
        "/*",
    ] {
        assert_format(
            &format!("gen x=1\n{tail}"),
            &format!("gen x = 1\n{tail}"),
            &StataFormatOptions::default(),
        );
    }
    assert_format(
        "/* closed */",
        "/* closed */\n",
        &StataFormatOptions::default(),
    );
}

#[test]
fn section_fences_preserve_spacing_and_blank_lines() {
    let options = StataFormatOptions::default();
    let source = "display 1\n\n\n\n//-------------------\n// =========\n*******************\n*  -----------\ndisplay 2\n";
    assert_format(source, source, &options);
    let tabs = "\r\n\r\n\t//\t══ \t\r\n\r\n\r\n\r\n\t*\t--\t \r\n";
    assert_format(tabs, tabs, &options);
    let headings =
        "display 1\n\n\n\n  ***A \n\t*****\tRegressions\t ***\n\n\n    *** Heading\ndisplay 2\n";
    assert_format(headings, headings, &options);
    assert_format(
        "    ** Heading\n    * ** Heading\n    //*** Heading\n",
        "** Heading\n* ** Heading\n// *** Heading\n",
        &options,
    );
    assert_format(
        "display 1 //---  \n\n\n\n//-=-\n// \t\n//x \n",
        "display 1  // ---\n\n// -=-\n//\n// x\n",
        &options,
    );
}

#[test]
fn metadata_keeps_its_column() {
    let source =
        "  *! private\nprogram define p\r\n*! version 1\r\nif 1 {\n\t*! note\n* comment\n}\nend\n";
    let expected = "  *! private\nprogram define p\r\n*! version 1\r\n    if 1 {\n\t*! note\n        * comment\n    }\nend\n";
    assert_format(source, expected, &StataFormatOptions::default());
}

#[test]
fn comments_macros_and_protected_syntax() {
    let source = r#"program define p
* first ///
  and second
input x
  1
end
python:
  print("[aw=w]")
end
mata:
x = "  "
end
m:  y = 1
custom `a'`b' ${ITEMS} ///
      [pw=1]
local p = `name'_`suffix'
if x display "}"
end"#;
    let expected = r#"program define p
    * first ///
  and second
    input x
  1
end
    python:
  print("[aw=w]")
end
    mata:
x = "  "
end
    m:  y = 1
    custom `a'`b' ${ITEMS} ///
      [pw=1]
    local p = `name'_`suffix'
    if x display "}"
end"#;
    assert_format(
        source,
        &format!("{expected}\n"),
        &StataFormatOptions::default(),
    );
}

#[test]
fn egen_preserves_varlists_and_derived_labels() {
    let options = StataFormatOptions::default();
    for rhs in ["rowtotal(x* other)", "std(y+1)", "rank(y+1)"] {
        let input = format!("egen z={rhs} if x>0\ngenerate w=x*y\n");
        let expected = format!("egen z = {rhs} if x > 0\ngenerate w = x * y\n");
        assert_format(&input, &expected, &options);
    }
    assert_format(
        "egen z=rowtotal(x* ///\n    other) if x>0\n",
        "egen z = rowtotal(x* ///\n    other) if x > 0\n",
        &options,
    );
}

#[test]
fn opaque_assignments_wrap_after_the_equals_sign() {
    let head = "by hhidpn (wid), sort: egen byte keep_start =";
    let rhs = "max((age >= `initial_age' - `initial_age_tol' & age <= `initial_age' + `initial_age_tol'))";
    let compact = format!("{head} {rhs}\n");
    let wrapped = format!("{head} ///\n    {rhs}\n");
    // At 80 columns even the continuation overflows. The RHS stays verbatim.
    for (width, expected) in [(80, &wrapped), (135, &wrapped), (136, &compact)] {
        let options =
            StataFormatOptions::default().with_line_width(LineWidth::try_from(width).unwrap());
        for source in [&compact, &wrapped] {
            assert_format(source, expected, &options);
        }
    }

    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(80).unwrap());
    let assignment = "by hhhid: egen byte tag_mixed = max((black1 != black2) & !missing(black1) & !missing(black2))\n";
    assert_format(
        &assignment.replace("byte ", "byte    "),
        &assignment.replace(" = ", " = ///\n    "),
        &options,
    );
}

#[test]
fn multiline_opaque_assignments_fit_the_first_physical_line() {
    let head = "by id: egen double health_quantity =";
    let rhs = "rowtotal(procedure1 procedure2 ///\n        procedure3)";
    let inline = format!("{head} {rhs}\n");
    let wrapped = format!("{head} ///\n    {rhs}\n");
    for (width, expected) in [(50, &wrapped), (80, &inline)] {
        let options =
            StataFormatOptions::default().with_line_width(LineWidth::try_from(width).unwrap());
        for source in [&inline, &wrapped] {
            assert_format(source, expected, &options);
        }
    }
}

#[test]
fn opaque_assignments_keep_qualifiers_and_punctuation() {
    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(48).unwrap());
    let head = "egen double long_measure =";
    let rhs = "rowtotal(inc*  `more' var2)";
    for (suffix, expected) in [
        (" if active", " if active"),
        (
            " if eligible & income > 1",
            " ///\n    if eligible & income > 1",
        ),
        (", missing", ", missing"),
    ] {
        assert_format(
            &format!("{head} {rhs}{suffix}\n"),
            &format!("{head} ///\n    {rhs}{expected}\n"),
            &options,
        );
    }
    // Computed names can also make a regular assignment opaque.
    assert_format(
        "replace long_measure = annual_`measure' + bonus_`measure' if age>50\n",
        "replace long_measure = ///\n    annual_`measure' + bonus_`measure' ///\n    if age > 50\n",
        &options,
    );
    assert_format(
        &format!("#delimit ;\n{head} {rhs};\n#delimit cr\n"),
        &format!("#delimit ;\n{head}\n    {rhs};\n#delimit cr\n"),
        &options,
    );
    for source in [
        format!("{head} /// keep\n    {rhs}\n"),
        format!("{head} {rhs} // fmt: skip\n"),
        format!("#delimit ;\n{head} {rhs}\n    ;\n#delimit cr\n"),
    ] {
        assert_format(&source, &source, &options);
    }
}

#[test]
fn empty_suites_and_delimiters() {
    let source = "#delimit ;\nif 1 {; display 1;\n  display 2; };\n#delimit cr\nif 1 {\n // x\n }";
    let expected =
        "#delimit ;\nif 1 {; display 1;\n    display 2; };\n#delimit cr\nif 1 {\n    // x\n}\n";
    assert_format(source, expected, &StataFormatOptions::default());
}

#[test]
fn options_and_physical_lines() {
    let options = StataFormatOptions::default();
    assert_eq!(options.line_width().value(), 88);
    assert_eq!(options.indent_width().value(), 4);
    for (options, indent) in [
        (options.clone(), "    "),
        (options.clone().with_indent_style(IndentStyle::Tab), "\t"),
        (
            options.with_indent_width(IndentWidth::try_from(2).unwrap()),
            "  ",
        ),
    ] {
        let source = "\u{feff}  if 1 {\r\n\r\n\tdisplay 1\r  /* x\r\n   a */\n  }";
        let expected =
            format!("\u{feff}if 1 {{\r\n\r\n{indent}display 1\r{indent}/* x\r\n   a */\n}}\r\n");
        assert_format(source, &expected, &options);
    }
}

macro_rules! fixture {
    ($name:ident, $path:literal) => {
        #[test]
        fn $name() {
            let input = include_str!(concat!("../resources/test/fixtures/stuff/", $path, ".do"));
            let expected = std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
                    "tests/snapshots/format@{}.do.snap",
                    $path.replace('/', "__")
                )),
            )
            .unwrap();
            assert_ne!(input, expected);
            assert_format(input, &expected, &StataFormatOptions::default());
        }
    };
}

fixture!(operators, "expression/operators");
fixture!(arguments, "statement/arguments");
fixture!(syntax, "statement/syntax");
fixture!(plots, "statement/plots");
fixture!(continuations, "statement/continuations");
fixture!(comments, "comments");
fixture!(macros, "statement/macros");
fixture!(newlines, "newlines");
fixture!(suppression, "fmt_on_off/statements");
fixture!(protected, "statement/protected");

#[test]
fn consecutive_additions_fill_continuation_lines() {
    let options = StataFormatOptions::default();
    let source = r#"frame `fr_qm' {
    generate qm = "Q" + string(question, "%02.0f") + ": " + model_id_name + "(" + string(`counter') + ")"
}
"#;
    let expected = r#"frame `fr_qm' {
    generate qm = "Q" + string(question, "%02.0f") + ": " + model_id_name + "(" ///
        + string(`counter') + ")"
}
"#;
    assert_format(source, expected, &options);
    assert_format(
        "gen x=a+(b+c)*d /* keep */ + `m'+e\n",
        "gen x = a + (b + c) * d /* keep */ + `m'+e\n",
        &options,
    );
}

#[test]
fn logical_assignment_packs_continuations() {
    let expected = r"if 1 {
    if 1 {
        if 1 {
            by hhidpn: generate `fill' = (riwstat == 1) & (wid == `wid') ///
                & !missing(rwtr_nh_bfill[_n + 1]) & rwtr_nh_bfill[_n + 1] > 0 ///
                & (rwtresp == 0) & (rwtresp_sum > 0) & (rnhmliv == 1)
        }
    }
}
";
    let input = expected.replace(" ///\n                ", " ");
    // The second line above measures 81 columns with its continuation marker.
    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(81).unwrap());
    assert_format(&input, expected, &options);
    let narrower = r"if 1 {
    if 1 {
        if 1 {
            by hhidpn: generate `fill' = (riwstat == 1) & (wid == `wid') ///
                & !missing(rwtr_nh_bfill[_n + 1]) ///
                & rwtr_nh_bfill[_n + 1] > 0 & (rwtresp == 0) ///
                & (rwtresp_sum > 0) & (rnhmliv == 1)
        }
    }
}
";
    assert_format(
        &input,
        narrower,
        &options.with_line_width(LineWidth::try_from(80).unwrap()),
    );
}

#[test]
fn operator_chains_count_the_next_continuation() {
    let first = "generate in_sample = xrw_in_sample & ragey_e >= `age_lb'";
    let upper = "& ragey_e <= `age_ub'";
    let last = "& !missing(rshlt)";
    let input = format!("{first} {upper} {last}\n");
    for width in [77, 78, 79, 80, 81, 82] {
        let options =
            StataFormatOptions::default().with_line_width(LineWidth::try_from(width).unwrap());
        let expected = if width < 82 {
            format!("{first} ///\n    {upper} {last}\n")
        } else {
            format!("{first} {upper} ///\n    {last}\n")
        };
        assert_format(&input, &expected, &options);
    }

    for (width, input, expected) in [
        (
            31,
            "gen x=alpha+beta*gamma+delta_long\n",
            "gen x = alpha ///\n    + beta * gamma + delta_long\n",
        ),
        (
            32,
            "gen x=alpha+max(beta,gamma)+delta_long\n",
            "gen x = alpha ///\n    + max(beta, gamma) ///\n    + delta_long\n",
        ),
        (
            25,
            "gen x=alpha/beta*gamma_long\n",
            "gen x = alpha ///\n    / beta * gamma_long\n",
        ),
        (
            22,
            "#d ;\ngen x=alpha/beta*gamma_long;\n#d cr\n",
            "#d ;\ngen x = alpha / beta *\n    gamma_long;\n#d cr\n",
        ),
        // Even a fresh line cannot fit the comparison.
        (
            26,
            "gen x=alpha&verylongname>=threshold&final_condition\n",
            "gen x = alpha ///\n    & verylongname ///\n    >= threshold ///\n    & final_condition\n",
        ),
    ] {
        let options =
            StataFormatOptions::default().with_line_width(LineWidth::try_from(width).unwrap());
        assert_format(input, expected, &options);
    }
}

#[test]
fn operator_chains_preserve_grouping_and_gaps() {
    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(26).unwrap());
    let annotated = "gen x=alpha-beta /// keep\n+gamma-delta\n";
    for (input, expected) in [
        (
            "gen x=alpha|beta|long_name&y|z\n",
            "gen x = alpha | beta ///\n    | long_name & y | z\n",
        ),
        (
            "gen x=alpha-beta+long_name*y-z\n",
            "gen x = alpha - beta ///\n    + long_name * y - z\n",
        ),
        (
            "gen x=alpha/beta*some_long/y*z\n",
            "gen x = alpha / beta * ///\n    some_long / y * z\n",
        ),
        (
            "gen x=alpha+a-(b-c)-d\n",
            "gen x = alpha + a ///\n    - (b - c) - d\n",
        ),
        (
            "gen x=alpha*a/(b/c)/d\n",
            "gen x = alpha * a ///\n    / (b / c) / d\n",
        ),
        (
            annotated,
            "gen x = alpha ///\n    - beta /// keep\n    + gamma - delta\n",
        ),
        (
            "gen x=a+`b'-c+gamma_long-`d'*e\n",
            "gen x = a+`b'-c ///\n    + gamma_long-`d'*e\n",
        ),
        (
            "#d ;\ngen x=alpha-beta+gamma\n+delta-epsilon\n;\n#d cr\n",
            "#d ;\ngen x = alpha - beta + gamma\n    + delta - epsilon\n    ;\n#d cr\n",
        ),
    ] {
        assert_format(input, expected, &options);
    }
    assert_format(
        annotated,
        "gen x = alpha - beta /// keep\n    + gamma - delta\n",
        &options.with_line_width(LineWidth::try_from(29).unwrap()),
    );
}

#[test]
fn function_arguments_fill_continuation_lines() {
    let head = r#"local prefix = regexreplace(regexreplace(strtoname("`prefix'"), "_+","#;
    let input = format!("{head} \"_\"), \"_$\", \"\")\n");
    let wrapped = format!("{head} \"_\"), ///\n    \"_$\", \"\")\n");
    for (width, expected) in [
        (78, format!("{head} ///\n    \"_\"), \"_$\", \"\")\n")),
        (79, wrapped),
        (80, input.clone()),
        (85, input.clone()),
    ] {
        let options =
            StataFormatOptions::default().with_line_width(LineWidth::try_from(width).unwrap());
        assert_format(&input, &expected, &options);
    }

    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(26).unwrap());
    assert_format(
        "generate x = inlist(a, /// keep\n  100, 200)\n",
        "generate x = inlist(a, /// keep\n    100, 200)\n",
        &options,
    );
    assert_format(
        "#d ;\ngenerate x = inlist(a, 100, 200);\n#d cr\n",
        "#d ;\ngenerate x = inlist(a,\n    100, 200);\n#d cr\n",
        &options,
    );
    // The closing parenthesis is the only character beyond column 23.
    assert_format(
        "local x = max(a, bbbbbbbb, ccccccccc)\n",
        "local x = max(a, ///\n    bbbbbbbb, ///\n    ccccccccc)\n",
        &options.with_line_width(LineWidth::try_from(23).unwrap()),
    );
}

#[test]
fn qualifier_after_wrapped_assignment() {
    let head = "        by model_vendor, sort: replace `generate' = `generate'";
    let divisor = "/ `sum_vendor'";
    let condition = "if `touse'";
    let block = |body: &str| format!("if 1 {{\n    if 1 {{\n{body}\n    }}\n}}\n");
    let input = block(&format!("{head} {divisor} {condition}"));
    let wrapped = format!("{head} ///\n            {divisor}");
    for (width, expected) in [
        (80, block(&format!("{wrapped} {condition}"))),
        (
            81,
            block(&format!("{head} {divisor} ///\n            {condition}")),
        ),
        (88, input.clone()),
    ] {
        let options =
            StataFormatOptions::default().with_line_width(LineWidth::try_from(width).unwrap());
        assert_format(&input, &expected, &options);
    }

    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(80).unwrap());
    let long = r#"if model_vendor == "a long description of the current vendor""#;
    assert_format(
        &block(&format!("{head} {divisor} {long}")),
        &block(&format!("{wrapped} ///\n            {long}")),
        &options,
    );
    let annotated = format!("/// keep\n            {condition}");
    assert_format(
        &block(&format!("{head} {divisor} {annotated}")),
        &block(&format!("{wrapped} {annotated}")),
        &options,
    );
}

#[test]
fn time_series_qualifiers_wrap_at_logical_operators() {
    let first = "    by hhhid (wid): keep";
    let condition = "if trans_type == ${TRANS_TYPE_WIDOW}";
    let lead = "F.trans_type == ${TRANS_TYPE_WIDOW}";
    let block = |body: String| format!("frame sample {{\n{body}\n}}\n");
    let gap = " ///\n        ";
    let compact = block(format!("{first} {condition} | {lead}"));
    let original = block(format!("{first} {condition} |{gap}{lead}"));
    let expanded = block(format!("{first}{gap}{condition} |{gap}{lead}"));
    let wrapped = block(format!("{first} {condition}{gap}| {lead}"));
    for (width, expected) in [(80, &wrapped), (150, &compact)] {
        let options =
            StataFormatOptions::default().with_line_width(LineWidth::try_from(width).unwrap());
        for source in [&compact, &original, &expanded] {
            assert_format(source, expected, &options);
        }
    }
}

#[test]
fn time_series_expression_spacing() {
    let options = StataFormatOptions::default();
    assert_format(
        "generate a=L.x+F2.x-D.x*S4.x\nif f.d2.s4.x<.a & L.x!=. count\nreplace y=lD2s4.x+.5 if F.x==1\n",
        "generate a = L.x + F2.x - D.x * S4.x\nif f.d2.s4.x < .a & L.x != . count\nreplace y = lD2s4.x + .5 if F.x == 1\n",
        &options,
    );
    let source = "generate a = L.`var'+1\nregress y i.group##c.x L(1/3).x\n";
    assert_format(source, source, &options);
    let annotated = "keep if x == 1 /// include the next observation\n    | F.x == 2\n";
    assert_format(annotated, annotated, &options);
}

#[test]
fn logical_qualifier_breaks() {
    let head = "replace model_main = 1";
    let first = r#"if model_id_name_lower == "deepseek-v3-3.2""#;
    let rest = r#"& reasoning_effort == "medium" & `common'"#;
    let input = format!("{head} {first} {rest}\n");
    for (width, expected) in [
        (69, format!("{head} ///\n    {first} ///\n    {rest}\n")),
        (70, format!("{head} {first} ///\n    {rest}\n")),
        (88, format!("{head} {first} ///\n    {rest}\n")),
        (89, format!("{head} ///\n    {first} {rest}\n")),
        (108, input.clone()),
    ] {
        let options =
            StataFormatOptions::default().with_line_width(LineWidth::try_from(width).unwrap());
        assert_format(&input, &expected, &options);
    }
    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(50).unwrap());
    assert_format(
        "replace myvar = 1 if alpha == 1 & beta == 2 & gamma == 3 & delta == 4 & epsilon == 5\n",
        "replace myvar = 1 if alpha == 1 & beta == 2 ///\n    & gamma == 3 & delta == 4 & epsilon == 5\n",
        &options,
    );
}

#[test]
fn nested_option_arguments_preserve_literal_spacing() {
    let options = StataFormatOptions::default();
    for source in [
        "levelsof x, separate(a ( b )) local(l1)\n",
        "twoway (scatter y x), title(hello ( world ))\n",
        "graph bar y, title( hello ( world ) )\n",
        "graph bar y, title( ( a ) )\n",
        "graph bar y, title(a ( b ) c)\n",
        "twoway (scatter y x, mlabel(a ( b )))\n",
    ] {
        assert_format(source, source, &options);
    }
    assert_format(
        "regress y x, vce( cluster id ) opt(   ) level( 90 )\n",
        "regress y x, vce(cluster id) opt() level(90)\n",
        &options,
    );
}

#[test]
fn short_final_options() {
    let command =
        r#"        graph export "${GRAPH_DIR}/`prefix'_by_model_`complexity_value'.pdf","#;
    let block = |body: &str| format!("if 1 {{\n    if 1 {{\n{command} {body}\n    }}\n}}\n");
    let wrapped = block("///\n            replace");
    assert_format(
        &block("replace"),
        &wrapped,
        &StataFormatOptions::default().with_line_width(LineWidth::try_from(79).unwrap()),
    );
    for width in [80, 81, 84, 85] {
        let options =
            StataFormatOptions::default().with_line_width(LineWidth::try_from(width).unwrap());
        assert_format(&wrapped, &block("replace"), &options);
    }

    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(81).unwrap());
    assert_format(&block("name(  g  )"), &block("name(g)"), &options);
    assert_format(&block("name(g1)"), &block("name(g1)"), &options);
    assert_format(
        &block("replace as(pdf)"),
        &block("///\n            replace as(pdf)"),
        &options,
    );
    let annotated = block("/// keep\n            replace");
    assert_format(&annotated, &annotated, &options);

    let narrow = options.with_line_width(LineWidth::try_from(26).unwrap());
    assert_format(
        "marksample touse, novar  // long trailing comment\n",
        "marksample touse, ///\n    novar  // long trailing comment\n",
        &narrow,
    );
    assert_format(
        "#d ;\nlogit probability_outcome, or;  // note\n#d cr\n",
        "#d ;\nlogit probability_outcome,\n    or;  // note\n#d cr\n",
        &narrow,
    );
    assert_format(
        "#d ;\nlogit probability_outcome, or\n; gen x=1;\n#d cr\n",
        "#d ;\nlogit probability_outcome,\n    or; gen x = 1;\n#d cr\n",
        &narrow,
    );
    assert_format(
        "if flag graph export \"demo.pdf\", replace\n",
        "if flag ///\n    graph export \"demo.pdf\", ///\n    replace\n",
        &narrow,
    );
    assert_format(
        "#d ;\nlogit probability_outcome, or;\nregress probability_outcome, noc;\n#d cr\n",
        "#d ;\nlogit probability_outcome, or;\nregress probability_outcome,\n    noc;\n#d cr\n",
        &narrow,
    );
}

#[test]
fn short_final_continuations() {
    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(22).unwrap());
    // Both would overflow by four. The closing parenthesis counts.
    assert_format(
        "local x = max(a, bbbbbbbb, cccccccc)\n",
        "local x = max(a, ///\n    bbbbbbbb, cccccccc)\n",
        &options
            .clone()
            .with_line_width(LineWidth::try_from(19).unwrap()),
    );
    assert_format(
        "local x = max(a, bbbbbbbb, ccccccccc)\n",
        "local x = max(a, ///\n    bbbbbbbb, ///\n    ccccccccc)\n",
        &options
            .clone()
            .with_line_width(LineWidth::try_from(20).unwrap()),
    );
    assert_format(
        "gen x = abcdef + ghijkl + mno + stuv\n",
        "gen x = abcdef ///\n    + ghijkl + mno + stuv\n",
        &options,
    );
    for line in [
        "regress y x, aa bb cc\n",
        "gen x = abcdefg * 123\n",
        "gen x = 1 if flag\n",
    ] {
        assert_format(
            line,
            line,
            &options
                .clone()
                .with_line_width(LineWidth::try_from(16).unwrap()),
        );
    }
    let tabbed = options.clone().with_indent_style(IndentStyle::Tab);
    let nested = "if 1 {\r\n\tgen x = abcdefgh + 123\r\n}\r\n";
    assert_format(nested, nested, &tabbed);
    let semi = "#d ;\nregress price weight, robust;\n#d cr\n";
    assert_format(
        semi,
        semi,
        &options
            .clone()
            .with_line_width(LineWidth::try_from(24).unwrap()),
    );
    let authored = "#d ;\ngen x = 1\n    + 2\n    ;\n#d cr\n";
    assert_format(authored, authored, &options);
    let raw = "// fmt: off\ngen x=1 ///\n  +2\n// fmt: on\n";
    assert_format(raw, raw, &options);
}

#[test]
fn syntax_options_fill_continuations() {
    let options = "generate(name) age_lb(integer) age_ub(integer) nquantiles(integer)";
    let declaration = |gap: &str, items: &str| {
        format!("program define example\n    syntax varname,{gap}{items}\nend\n")
    };
    let gap = " ///\n        ";
    let compact = declaration(" ", options);
    let wrapped = declaration(gap, options);
    let expanded = declaration(gap, &options.replace(' ', gap));
    // The first two options occupy 38 columns plus four for the next marker.
    let split = wrapped.replace(" age_ub", &format!("{gap}age_ub"));
    let boundary = split.replace(" nquantiles", &format!("{gap}nquantiles"));
    for (width, expected) in [
        (41, &expanded),
        (42, &boundary),
        (43, &split),
        (80, &wrapped),
        (85, &wrapped),
        (86, &compact),
    ] {
        let settings =
            StataFormatOptions::default().with_line_width(LineWidth::try_from(width).unwrap());
        for source in [&compact, &expanded] {
            assert_format(source, expected, &settings);
        }
    }
}

#[test]
fn syntax_options_keep_declaration_boundaries() {
    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(80).unwrap());
    let expected = r"program define example
    syntax varname [, ///
        generate(name) age_lb(integer) age_ub(integer) nquantiles(integer)]
    syntax varname [aw pw/], ///
        generate(name) age_lb(integer) ///
        [age_ub(integer) nquantiles(integer) *]
    syntax varname, ///
        generate(name) age_lb(integer) /// keep
        age_ub(integer) nquantiles(integer)
end
";
    assert_format(&expected.replace(" ///\n        ", " "), expected, &options);
    let authored = "#delimit ;\nsyntax varname,\n    generate(name)\n    age_lb(integer)\n    age_ub(integer)\n    nquantiles(integer)\n    ;\n#delimit cr\n";
    assert_format(authored, authored, &options);
}

#[test]
fn shared_option_continuations() {
    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(55).unwrap());
    for head in ["syntax varname,", "regress outcome predictor,"] {
        let items = "noconstant noheader notable noomitted baselevels";
        assert_format(
            &format!("{head} {items}\n"),
            &format!("{head} ///\n    {items}\n"),
            &options,
        );
    }
    // At 53 columns msize(tiny) would fit only without the following marker.
    let plot = "twoway ///\n    (scatter y x, mcolor(navy) msymbol(o) ///\n    msize(tiny) mlwidth(none))\n";
    assert_format(
        &plot.replace(" ///\n    ", " "),
        plot,
        &options.with_line_width(LineWidth::try_from(53).unwrap()),
    );
}

#[test]
fn clauses_after_wrapped_varlists() {
    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(80).unwrap());
    let collapse = "collapse (median) PI=hPI (min) lb=`var' (max) ub=`var' ///\n    (median) mid=`var' (rawsum) weight=hweight ///\n    (rawsum) nobs";
    for suffix in ["[pw=hweight]", "[pw=hweight], by(bin)"] {
        let expected = format!("{collapse} {suffix}\n");
        assert_format(
            &format!("{collapse} ///\n    {suffix}\n"),
            &expected,
            &options,
        );
    }

    let first = "regress outcome predictor_one predictor_two predictor_three predictor_four";
    let last = "predictor_five";
    for tail in [
        "if sample == 1",
        "in 1/10000",
        "in 1/10",
        "[pw=hweight], robust",
        "if sample == 1 in 1/100 [pw=hweight], robust",
        "if sample == 1 & age > 60 in 1/100 [pw=hweight], robust",
    ] {
        let expected = format!("{first} ///\n    {last} {tail}\n");
        assert_format(&format!("{first} {last} {tail}\n"), &expected, &options);
    }
    let expanded = format!(
        "{first} ///\n    {last} ///\n    if sample == 1 ///\n    in 1/100 ///\n    [pw=hweight], robust\n"
    );
    assert_format(
        &expanded,
        &format!("{first} ///\n    {last} if sample == 1 in 1/100 [pw=hweight], robust\n"),
        &options,
    );
}

#[test]
fn varlist_breaks_count_continuation_markers() {
    let source = "regress outcome predictor_one predictor_two predictor_three predictor_four predictor_five if sample == 1 in 1/100 [pw=hweight], robust\n";
    // At 46 the second predictor fits only without the marker. The short
    // last option can still rejoin the preceding line within five columns.
    let narrow = StataFormatOptions::default().with_line_width(LineWidth::try_from(46).unwrap());
    assert_format(
        source,
        "regress outcome predictor_one ///\n    predictor_two predictor_three ///\n    predictor_four predictor_five ///\n    if sample == 1 in 1/100 [pw=hweight], robust\n",
        &narrow,
    );
    assert_format(
        source,
        "regress outcome predictor_one predictor_two ///\n    predictor_three predictor_four ///\n    predictor_five if sample == 1 in 1/100 ///\n    [pw=hweight], robust\n",
        &narrow
            .clone()
            .with_line_width(LineWidth::try_from(47).unwrap()),
    );
    for source in [
        "regress y c.z##i.group /// keep\n    x1-x4 L.x f_* if y == 1 in 2/100\n",
        "#delimit ;\nregress y c.z##i.group\n    x1-x4 L.x f_* if y == 1 in 2/100\n    ;\n#delimit cr\n",
    ] {
        assert_format(source, source, &narrow);
    }
}

#[test]
fn clauses_wrap_at_the_last_fitting_break() {
    let source = "regress y x if sample == 1 in 1/100 [pw=hweight], robust\n";
    // The range fits on the first line at 39 columns including the marker.
    for (width, expected) in [
        (
            38,
            "regress y x if sample == 1 ///\n    in 1/100 [pw=hweight], robust\n",
        ),
        (
            39,
            "regress y x if sample == 1 in 1/100 ///\n    [pw=hweight], robust\n",
        ),
        (56, source),
    ] {
        let options =
            StataFormatOptions::default().with_line_width(LineWidth::try_from(width).unwrap());
        assert_format(source, expected, &options);
    }
}

#[test]
fn clause_wrapping_preserves_trivia_and_weight_spelling() {
    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(80).unwrap());
    let weighted = "regress y `controls' ///\n    x if `touse' in 1/100 [aw=w+1], robust\n";
    assert_format(weighted, &weighted.replace("w+1", "w + 1"), &options);
    let observed = format!("{weighted}display e(wexp)\n");
    assert_format(&observed, &observed, &options);
    for source in [
        "regress y /// predictors\n    x if sample == 1 in 1/100 [pw=hweight], robust\n",
        "regress y x /// sample\n    if sample == 1 /// rows\n    in 1/100 /// weight\n    [pw=hweight], robust\n",
        "syntax varname [aw pw/] [, Detail]\n",
        "#delimit ;\ncollapse (mean) avg=x\n    (sum) total=y if sample == 1 in 1/100 [pw=hweight], by(bin);\n#delimit cr\n",
        "#delimit ;\nregress y x\n    if sample == 1\n    in 1/100 [pw=hweight], robust\n    ;\n#delimit cr\n",
    ] {
        assert_format(source, source, &options);
    }
}

#[test]
fn using_after_wrapped_arguments() {
    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(80).unwrap());
    let head = "use first second third fourth fifth sixth seventh eighth ninth ///\n    tenth eleventh twelfth";
    let clause = r#"using "${INPUT_FILE}""#;
    for suffix in ["", ", clear", ", clear nolabel"] {
        let expected = format!("{head} {clause}{suffix}\n");
        let split = format!("{head} ///\n    {clause}{suffix}\n");
        assert_format(&expected, &expected, &options);
        assert_format(&split, &expected, &options);
    }

    let long = r#"using "${INPUT_FILE}/long/long/path/observations.dta", clear"#;
    assert_format(
        &format!("{head} {long}\n"),
        &format!("{head} ///\n    {long}\n"),
        &options,
    );
    for source in [
        "merge 1:1 first second /// ids\n    third fourth using \"records.dta\", nogen keep(master)\n",
        "use x y /// before using\n    using \"data.dta\", clear\n",
        "#d ;\nuse x y\n    using \"data.dta\", clear\n    ;\n#d cr\n",
    ] {
        assert_format(source, source, &options);
    }
}

#[test]
fn first_option_after_wrapped_arguments() {
    let head = "    tabulate model_id_name treatment";
    let qualifier = r#"if system_prompt_id_name == "`prt'" & valid_response,"#;
    let block = |body: &str| format!("foreach prt in a b {{\n{body}\n}}\n");
    let input = block(&format!("{head} {qualifier} missing"));
    for (width, expected) in [
        (
            68,
            block(&format!("{head} ///\n        {qualifier} missing")),
        ),
        (
            69,
            block(&format!("{head} ///\n        {qualifier} missing")),
        ),
        (
            88,
            block(&format!("{head} ///\n        {qualifier} missing")),
        ),
        (94, input.clone()),
        (98, input.clone()),
    ] {
        let options =
            StataFormatOptions::default().with_line_width(LineWidth::try_from(width).unwrap());
        assert_format(&input, &expected, &options);
    }
    let options = StataFormatOptions::default();
    assert_format(
        &block(&format!(
            "{head} {qualifier} missing nolabel matcell(frequencies)"
        )),
        &block(&format!(
            "{head} ///\n        {qualifier} missing nolabel ///\n        matcell(frequencies)"
        )),
        &options,
    );
    let comment = block(&format!("{head} {qualifier} /// keep\n        missing"));
    assert_format(
        &comment,
        &block(&format!(
            "{head} ///\n        {qualifier} /// keep\n        missing"
        )),
        &options,
    );
}

#[test]
fn first_option_avoids_an_overlong_continuation() {
    let head = "tabstat xrw_atot*,";
    let first = "statistics(count mean min p1 q p99 max)";
    let rest = "columns(statistics) varwidth(16) missing";
    let input = format!("{head} {first} {rest}\n");
    let split = format!("{head} {first} ///\n    {rest}\n");
    let comma = format!("{head} ///\n    {first} {rest}\n");
    for width in [62, 79, 80, 83, 84] {
        let options =
            StataFormatOptions::default().with_line_width(LineWidth::try_from(width).unwrap());
        let expected = if width == 84 { &comma } else { &split };
        for source in [&input, &split, &comma] {
            assert_format(source, expected, &options);
        }
    }

    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(84).unwrap());
    assert_format(
        &format!("if 1 {{\n    {input}}}\n"),
        &format!("if 1 {{\n    {head} {first} ///\n        {rest}\n}}\n"),
        &options,
    );
    let narrow = options.with_line_width(LineWidth::try_from(80).unwrap());
    let annotated = format!("{head} /// keep\n    {first} {rest}\n");
    assert_format(&annotated, &annotated, &narrow);
    let authored = format!("#d ;\n{head}\n    {first} {rest}\n    ;\n#d cr\n");
    assert_format(&authored, &authored, &narrow);
}

#[test]
fn first_option_with_semicolon_reflow() {
    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(38).unwrap());
    let command = "regress outcome predictor_a predictor_b predictor_c, robust";
    let input = format!("{command}\n#d ;\n{command};\n#d cr\n");
    let cr = "regress outcome predictor_a ///\n    predictor_b predictor_c, robust";
    let semi = "regress outcome predictor_a\n    predictor_b predictor_c,";
    assert_format(
        &input,
        &format!("{cr}\n#d ;\n{semi} robust;\n#d cr\n"),
        &options,
    );
    assert_format(
        &input,
        &format!("{cr}\n#d ;\n{semi}\n    robust;\n#d cr\n"),
        &options.with_magic_trailing_semicolon(MagicTrailingSemicolon::Ignore),
    );
}

#[test]
fn target_width() {
    for width in [87, 88, 89, 93, 94] {
        let start = format!(
            "regress outcome {},",
            "x".repeat(width - "regress outcome , level(95)".len())
        );
        let input = format!("{start} level(95)\n");
        assert_eq!(input.trim_end().len(), width);
        let expected = if width > 93 {
            format!("{start} ///\n    level(95)\n")
        } else {
            input.clone()
        };
        assert_format(&input, &expected, &StataFormatOptions::default());
    }
    let narrow = StataFormatOptions::default().with_line_width(LineWidth::try_from(26).unwrap());
    assert_format(
        "regress price weight, robust",
        "regress price weight, robust\n",
        &narrow,
    );
    assert_format(
        "if 1 {\r\nregress price weight, robust\r\n}\r\n",
        "if 1 {\r\n\tregress price ///\r\n\t\tweight, robust\r\n}\r\n",
        &narrow.clone().with_indent_style(IndentStyle::Tab),
    );
    assert_format(
        "if 1 {\ngen y=long_variable_name+second\n}\n",
        "if 1 {\n  gen y = long_variable_name ///\n    + second\n}\n",
        &narrow
            .clone()
            .with_indent_width(IndentWidth::try_from(2).unwrap()),
    );
    assert_format(
        "generate x = inlist(a, 100, 200)\n",
        "generate x = inlist(a, ///\n    100, 200)\n",
        &narrow,
    );
    let literal = "generate text = \"an unbreakable value with spaces\"\n";
    assert_format(literal, literal, &narrow);
}

#[test]
fn endings_and_suppressed_bytes() {
    let options = StataFormatOptions::default();
    for (input, expected) in [
        ("", ""),
        ("su//", "su//\n"),
        ("#d\n*", "#d\n*"),
        ("#d ;\n* tail;", "#d ;\n* tail;\n"),
        (" \n\t\n", ""),
        ("\u{feff}", "\u{feff}"),
        ("\n\nassert 1  \n\t \n", "assert 1\n"),
        ("//hi   \r\n\r\n\r\nassert 1\t", "// hi\r\n\r\nassert 1\r\n"),
        (
            "\u{feff}  assert 1\r\nassert 2\nassert 3",
            "\u{feff}assert 1\r\nassert 2\nassert 3\r\n",
        ),
        ("// fmt: off\ngen x=  2  ", "// fmt: off\ngen x=  2  "),
        (
            "#d ;\n  gen x=1; gen y=2; // fmt: skip\n#d cr",
            "#d ;\ngen x = 1; gen y=2; // fmt: skip\n#d cr\n",
        ),
        (
            "// fmt: off\n#d ;\n// fmt: on\ngen x=2;\n#d cr\n",
            "// fmt: off\n#d ;\n// fmt: on\ngen x = 2;\n#d cr\n",
        ),
        ("gen x=1 //noqa: ABR001\n", "gen x=1  //noqa: ABR001\n"),
    ] {
        assert_format(input, expected, &options);
    }
}

#[test]
fn metadata_preserves_statements_terminating_on_its_line() {
    for mode in [
        MagicTrailingSemicolon::Respect,
        MagicTrailingSemicolon::Ignore,
    ] {
        let options = StataFormatOptions::default().with_magic_trailing_semicolon(mode);
        for prefix in [
            "gen a=1\n    ;",
            "gen a=1\n    + 2; gen y=1;",
            "gen a=1\n    ; gen y=1;",
        ] {
            let source =
                format!("#delimit ;\ngen x=0;\n{prefix} *! note;\ngen z=2;\n#delimit cr\n");
            let expected = source.replace("x=0", "x = 0").replace("z=2", "z = 2");
            assert_format(&source, &expected, &options);
        }
    }
}

#[test]
fn suppression_directives_before_a_terminator_are_ignored() {
    let options = StataFormatOptions::default();
    for (open, indent, close) in [("", "", ""), ("if 1 {;\n", "    ", "};\n")] {
        let source = format!(
            "#delimit ;\n{open}{indent}gen x=1\n{indent}    // fmt: off\n{indent}    ;\n{indent}gen y=2;\n{indent}// fmt: on\n{close}#delimit cr\n"
        );
        assert_format(&source, &source.replace('=', " = "), &options);
        let source = format!(
            "#delimit ;\n{open}{indent}// fmt: off\n{indent}gen x=1\n{indent}    // fmt: on\n{indent}    ;\n{indent}gen y=2;\n{close}#delimit cr\n"
        );
        assert_format(&source, &source, &options);
    }
}

#[test]
fn suppression_directives_after_a_continuation_are_ignored() {
    let options = StataFormatOptions::default();
    let source = "gen x=1 ///\n// fmt: off\ngen y=2\n// fmt: on\n";
    assert_format(source, &source.replace('=', " = "), &options);
    let source = "// fmt: off\ngen x=1 ///\n// fmt: on\ngen y=2\n";
    assert_format(source, source, &options);
    let source = "mata: ///\n// fmt: off\nx = 1\nend\ngen y=2\n";
    assert_format(source, &source.replace("y=2", "y = 2"), &options);
}

#[test]
fn skip_follows_multiline_block_trivia() {
    let options = StataFormatOptions::default();
    for gap in [" /*abc\n*/ ", " /*a /*b*/\r\n*/ /*c*/ "] {
        let source = format!("generate text = `left' + a+b + `right'{gap}// fmt: skip\ngen x=1\n");
        assert_format(&source, &source.replace("gen x=1", "gen x = 1"), &options);
    }
    let detached = "gen x=1\n/*abc\n*/  // fmt: skip\n";
    assert_format(
        detached,
        &detached.replace("gen x=1", "gen x = 1"),
        &options,
    );
}

#[test]
fn magic_trailing_semicolon_preserves_option_groups() {
    let source = r#"#delimit ;
esttab q04 q04_int q04p q04p_int q08_btc q08_btc_int
    using "${TABLE_DIR}/tbl_main.tex", replace
    b(3) se(3)
    label
    order(1.female *female#*model_vendor)
    nodepvars
    numbers
    nonotes
    compress
    nor2
    noobs
    noomitted
    nobaselevels
    mgroups("S\&P 500 (Q1)" "S\&P 500 (Q1, all models)" "Bitcoin (Q2)",
        pattern(1 0 1 0 1 0)
        prefix(\multicolumn{@span}{c}{) suffix(}) span
        erepeat(\cmidrule(lr){@span})
    )
    nomtitles
    booktabs
    star(* 0.10 ** 0.05 *** 0.01)
    ;
#delimit cr
"#;
    let options = StataFormatOptions::default();
    assert_format(source, source, &options);
    let short = "#d ;\nregress y x,\n robust   level( 90 )\n; // note\n#d cr\n";
    assert_format(
        short,
        "#d ;\nregress y x,\n    robust level(90)\n    ;  // note\n#d cr\n",
        &options,
    );
    assert_format(
        short,
        "#d ;\nregress y x, robust level(90);  // note\n#d cr\n",
        &options.with_magic_trailing_semicolon(MagicTrailingSemicolon::Ignore),
    );
}

#[test]
fn only_the_option_comma_tightens_after_raw_arguments() {
    let options = StataFormatOptions::default();
    for (head, tail) in [
        ("do f.do (a , b)", "nostop"),
        ("do f.do [a , b]", "nostop"),
        ("run f.do (a , b)", "/* note */ nostop"),
        ("graph twoway (scatter y x, title(a , b))", "name(g)"),
        ("export delimited (a , b) using f.csv", "replace"),
    ] {
        let expected = format!("{head}, {tail}\n");
        assert_format(&format!("{head} , {tail}\n"), &expected, &options);
    }
}

#[test]
fn magic_trailing_semicolon_keeps_raw_argument_gaps() {
    assert_format(
        "#d ;\ndisplay \"alpha\"\n  \"beta\"\n;\n#d cr\n",
        "#d ;\ndisplay \"alpha\"\n  \"beta\"\n    ;\n#d cr\n",
        &StataFormatOptions::default(),
    );
}

#[test]
fn magic_trailing_semicolon_indents_authored_breaks_only() {
    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(20).unwrap());
    for (options, indent) in [
        (options.clone().with_indent_style(IndentStyle::Tab), "\t"),
        (
            options
                .clone()
                .with_indent_width(IndentWidth::try_from(2).unwrap()),
            "  ",
        ),
    ] {
        assert_format(
            "#d ;\nif 1 {;\nregress y x\n z w, robust level(90)\n;\n};\n#d cr\n",
            &format!(
                "#d ;\nif 1 {{;\n{indent}regress y x\n{indent}{indent}z w, robust level(90)\n{indent}{indent};\n}};\n#d cr\n"
            ),
            &options,
        );
    }
    assert_format(
        "#d ;\ngen x=1\n+ 2 // ok\n;\n#d cr\n",
        "#d ;\ngen x = 1\n    + 2  // ok\n    ;\n#d cr\n",
        &options,
    );
    assert_format(
        "#d ;\ngen x=1\n; gen y=2;\n#d cr\n",
        "#d ;\ngen x = 1; gen y = 2;\n#d cr\n",
        &StataFormatOptions::default(),
    );
    assert_format(
        "#d ;\nregress y x, level(95);\n#d cr\n",
        "#d ;\nregress y x,\n    level(95);\n#d cr\n",
        &options,
    );
}

#[test]
fn skip_on_terminator_protects_the_whole_statement() {
    let short = "#d ;\ngen x=1\n    ; // fmt: skip\n#d cr\n";
    let long = "#d ;\nregress price mpg weight headroom trunk length turn displacement, level(95)    vce(robust)\n    ; // fmt: skip\n#d cr\n";
    let adjacent = "#d ;\ngen a=1;  gen x=1\n    ; // fmt: skip\ngen y=2;\n#d cr\n";
    let expected = "#d ;\ngen a = 1;  gen x=1\n    ; // fmt: skip\ngen y = 2;\n#d cr\n";
    for width in [20, 88] {
        let options =
            StataFormatOptions::default().with_line_width(LineWidth::try_from(width).unwrap());
        assert_format(short, short, &options);
        assert_format(long, long, &options);
        assert_format(adjacent, expected, &options);
    }

    let nested =
        "#d ;\r\nif 1 {;\r\n  gen x=1+2\r\n  ;  // fmt: skip\r\ngen y=2;\r\n};\r\n#d cr\r\n";
    let options = StataFormatOptions::default();
    assert_format(
        nested,
        &nested.replace("gen y=2;", "    gen y = 2;"),
        &options,
    );
    assert_format(
        "#d ;\ngen x=1;\n// fmt: skip\ngen y=2;\n#d cr\n",
        "#d ;\ngen x = 1;\n// fmt: skip\ngen y = 2;\n#d cr\n",
        &options,
    );
}

#[test]
fn command_text_and_local_calls() {
    let options = StataFormatOptions::default();
    for input in [
        "regress y   x [pw = z],   level(95)\nassert e(cmdline) != \"\"\n",
        "quietly regress y [aw=1+y]\ndisplay \"`e(wexp)'\"\n",
        "reg y   x [aw=w+1]\ndisplay \"`: di e(cmdline)'\"\n",
        "reg y   x [aw=w+1]\nlocal text `=e(cmd/*c*/line)'\n",
        "reg y   x, nocons\nlocal s `=length(`\"a \" b\"') + length(e(cmd/*c*/line))'\n",
        "reg y   x, nocons\nlocal x ${g`=length(e(cmd/*c*/line))'}\n",
        "reg y   x, nocons\nlocal x ${g`=length(e( ///\n    cmdline))'}\n",
        "reg y x [aw=w+1]\ndisplay \"`: di e(wexp)'\"\n",
        "reg y x [aw=w+1]\nlocal n `=length(e(w/*c*/exp))'\n",
        "reg y x [aw=w+1]\nlocal s `=length(`\"a \" b\"') + length(e(w/*c*/exp))'\n",
        "reg y x [aw=w+1]\nlocal n ${g`=length(e(w/*c*/exp))'}\n",
        "reg y x [aw=w+1]\nlocal n ${g`=length(e( /// note )\n    wexp))'}\n",
        "quietly regress y [aw = 1+y]\ndisplay e(w/* split */exp)\n",
        "quietly regress price mpg [pw = weight]\nlocal field cmdline\nassert strpos(e(`field'), \"[pw=\") > 0\n",
        "quietly regress price mpg [pw = weight]\ndisplay \"`e(`field')'\"\n",
        "program define p\n    display r(cmd/* join */line)\nend\nsum x   y, meanonly\np\n",
        "program define reg\n    display \"`0'\"\nend\nreg y   x [pw = z],   level(95)\n",
        "program define `name'\n    display \"`0'\"\nend\nreg y   x [pw = z],   level(95)\n",
        "local msg   a    b\nlocal expr = foo (  1 )\n",
    ] {
        assert_format(input, input, &options);
    }
}

#[test]
fn noqa_requires_a_complete_marker() {
    for (marker, active) in [
        ("noqa-example", false),
        ("noqaλ", false),
        ("noqa.", false),
        ("noqa: ABR001 -- explanation", true),
        ("NOQA\u{2003}-- explanation", true),
        ("noqa", true),
    ] {
        let statement = if active { "gen x=1+2" } else { "gen x = 1 + 2" };
        assert_format(
            &format!("gen x=1+2 // {marker}\n"),
            &format!("{statement}  // {marker}\n"),
            &StataFormatOptions::default(),
        );
    }
}

#[test]
fn comments_after_literal_backticks_preserve_spacing() {
    assert_format(
        "local x = \"a`b\" // it's \" +   1\ndisplay \"`x'\"\n",
        "local x = \"a`b\"  // it's \" +   1\ndisplay \"`x'\"\n",
        &StataFormatOptions::default(),
    );
}

#[test]
fn slashes_after_block_comments_preserve_macro_values() {
    let source = r#"local x http:/*c*///example.com
display "`x'"
local x a/*c*////b
if 1 {
    display "`x'"
}
"#;
    assert_format(source, source, &StataFormatOptions::default());
}

#[test]
fn comment_joins_and_terminators() {
    let options = StataFormatOptions::default();
    for (input, expected) in [
        ("if 1 {gen x=1+2\n}", "if 1 {gen x=1+2\n}\n"),
        ("gen x=4//*note*/2", "gen x = 4//*note*/2\n"),
        ("gen x=4//*a\n*/2+3", "gen x = 4//*a\n*/2 + 3\n"),
        ("#d ;\ngen x=`y'   ;\n#d cr", "#d ;\ngen x=`y';\n#d cr\n"),
        (
            "#d ;\ngen y=1; *! note;\n#d cr",
            "#d ;\ngen y=1; *! note;\n#d cr\n",
        ),
        (
            "gen t=1 /*hello*/// inline",
            "gen t = 1 /*hello*/// inline\n",
        ),
        (
            "gen t=1 /*hello*/ // inline",
            "gen t = 1 /*hello*/  // inline\n",
        ),
        ("/* c */ //comment", "/* c */  // comment\n"),
        ("if 1 {\rgen y=1+2\r}", "if 1 {\r    gen y = 1 + 2\r}\r"),
        (
            "program   define p  ,rclass\nend",
            "program define p, rclass\nend\n",
        ),
    ] {
        assert_format(input, expected, &options);
    }
    let narrow = options.with_line_width(LineWidth::try_from(20).unwrap());
    assert_format(
        "#d ;\ngen y=1; gen x=2;\n#d cr",
        "#d ;\ngen y = 1; gen x = 2;\n#d cr\n",
        &narrow,
    );
    assert_format(
        "if 1 {\rgen y=1+2\r}",
        "if 1 {\r    gen y = 1 + 2\r}\r",
        &narrow,
    );
}

#[test]
fn new_breaks_use_the_first_surviving_line_ending() {
    assert_format(
        "if 1 {\r gen x=1+2 ///\n+ 3\r}\r",
        "if 1 {\r    gen x = 1 + 2 + 3\r}\r",
        &StataFormatOptions::default(),
    );
    let options = StataFormatOptions::default().with_line_width(LineWidth::try_from(12).unwrap());
    for source in [
        "\r\nassert 1\ngen x=1+123456",
        "assert ///\r\n 1\ngen x=1+123456",
    ] {
        assert_format(source, "assert 1\ngen x = 1 ///\n    + 123456\n", &options);
    }
}

#[path = "../../../tests/fixtures/ssc.rs"]
mod ssc;

#[test]
fn full_corpus() {
    ssc::for_each(|name, source, row| {
        let options = StataFormatOptions::default();
        match format_module_source(source, options.clone()) {
            Ok(printed) => {
                let output = printed.as_code();
                let status = if source == output {
                    "unchanged"
                } else {
                    "changed"
                };
                assert_eq!(row["format"].as_str(), Some(status), "{name}");
                let second = format_module_source(output, options).unwrap();
                assert!(output == second.as_code(), "unstable formatting in {name}");
            }
            Err(stuff_stata_formatter::FormatModuleError::ParseError(err)) => {
                assert_eq!(row["format"].as_str(), Some("refused"), "{name}");
                assert_eq!(row["reason"].as_str().unwrap(), err.to_string(), "{name}");
            }
            Err(err) => panic!("{name}: {err}"),
        }
    });
}
