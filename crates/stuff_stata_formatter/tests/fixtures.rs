use ruff_formatter::FormatOptions;
use stuff_stata_formatter::{
    StataFormatOptions, format_module_source,
    options::{IndentStyle, IndentWidth},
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
    assert_format(source, expected, &StataFormatOptions::default());
}

#[test]
fn empty_suites_and_delimiters() {
    let source = "#delimit ;\nif 1 {; display 1;\n  display 2; };\n#delimit cr\nif 1 {\n // x\n }";
    let expected =
        "#delimit ;\nif 1 {; display 1;\n    display 2; };\n#delimit cr\nif 1 {\n    // x\n}";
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
            format!("\u{feff}if 1 {{\r\n\r\n{indent}display 1\r{indent}/* x\r\n   a */\n}}");
        assert_format(source, &expected, &options);
    }
}
