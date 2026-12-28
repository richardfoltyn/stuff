//! Exercise the parser limits directly, beyond the shallow generated grammar.
use super::checks;
use ruff_text_size::Ranged;
use stuff_stata_ast::{Expr, Mod, Stmt};
use stuff_stata_parser::{ParseErrorType, ParseOptions, parse_module, parse_unchecked};

#[test]
fn statement_depth() {
    for (open, close) in [("if 1 {\n", "}\n"), ("if 1 ", ""), ("program p\n", "end\n")] {
        for depth in [127, 128, 129] {
            let source = format!(
                "sum x\n{}display 1\n{}count\n",
                open.repeat(depth),
                close.repeat(depth)
            );
            let parsed = parse_unchecked(&source, ParseOptions::default());
            let Mod::Module(module) = parsed.syntax();
            assert_eq!(&source[module.body.last().unwrap().range()], "count");
            let mut inner = &module.body[1];
            for _ in 0..depth.min(128) {
                inner = match inner {
                    Stmt::Block(block) => &block.body[0],
                    Stmt::If(branch) => &branch.body,
                    Stmt::Program(program) => &program.body[0],
                    _ => panic!("lost nested statement in {open:?} at depth {depth}"),
                };
            }
            if depth <= 128 {
                assert!(parsed.has_valid_syntax());
                assert_eq!(&source[inner.range()], "display 1");
                assert!(checks::fix_validity(&source).starts_with("summarize x\n"));
            } else {
                let first = &parsed.errors()[0];
                assert_eq!(first.error, ParseErrorType::NestingLimit);
                assert_eq!(first.start().to_usize(), "sum x\n".len() + 128 * open.len());
            }
            checks::parse_simple(&source);
            checks::combined(&source);
        }
    }
}

// An expression beyond the limit stays valid but must survive edits verbatim.
fn expression(rhs: &str, opaque: bool) {
    let source = format!("sum x\nlocal y={rhs}\ncount\n");
    let parsed = parse_module(&source).unwrap();
    let [_, Stmt::Macro(definition), last] = parsed.suite().as_slice() else {
        panic!("lost statement around expression");
    };
    assert_eq!(&source[last.range()], "count");
    let expr = definition.expression.as_ref().unwrap();
    assert_eq!(&source[expr.range()], rhs);
    assert_eq!(matches!(expr, Expr::Opaque(_)), opaque);
    checks::parse_simple(&source);
    checks::combined(&source);
}

#[test]
fn expression_depth() {
    for (open, close) in [("(", ")"), ("abs(", ")"), ("x[", "]"), ("-", "")] {
        for depth in [127, 128, 129] {
            let rhs = format!("{}1{}", open.repeat(depth), close.repeat(depth));
            expression(&rhs, depth >= 128);
        }
    }
}

#[test]
fn binary_expression_position() {
    // The final binary operation ends at token 511, 512 or 513 respectively.
    let prefix = "1+".repeat(255);
    expression(&format!("{prefix}1"), false);
    expression(&format!("{prefix}-1"), false);
    expression(&format!("{prefix}1+1"), true);
}
