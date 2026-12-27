use crate::{ParseErrorType, ParseOptions, parse_module, parse_unchecked};
use ruff_text_size::Ranged;
use stuff_stata_ast::{Expr, Operator, ProtectedKind, Stmt, token::TokenKind};

#[test]
fn command_structure() {
    let source = "by id (t): qui reg y x [pw=w+1] if _n < _N in 1/10 using data, nocons l(90)\nsyntax [aw fw iw pw/] [, Detail noCONStant]\nif x == 1 sum reg, d";
    let parsed = parse_module(source).unwrap();
    let [
        Stmt::Command(command),
        Stmt::Command(syntax),
        Stmt::If(if_stmt),
    ] = parsed.suite().as_slice()
    else {
        panic!()
    };
    assert_eq!(
        command
            .prefixes
            .iter()
            .map(|p| &source[p.name])
            .collect::<Vec<_>>(),
        ["by", "qui"]
    );
    assert_eq!(&source[command.name], "reg");
    assert_eq!(&source[command.varlist.unwrap()], "y x");
    assert_eq!(&source[command.weights[0].names[0]], "pw");
    assert_eq!(
        &source[command.weights[0].expression.as_ref().unwrap().range()],
        "w+1"
    );
    let Some(Expr::BinOp(condition)) = &command.qualifier else {
        panic!()
    };
    assert_eq!(condition.op, Operator::Less);
    assert_eq!(&source[condition.left.range()], "_n");
    assert_eq!(&source[condition.right.range()], "_N");
    assert_eq!(&source[command.in_range.as_ref().unwrap().range], "in 1/10");
    assert_eq!(&source[command.using.unwrap()], "data");
    assert_eq!(&source[command.options[1].argument.unwrap()], "(90)");
    assert_eq!(syntax.weights[0].names.len(), 4);
    assert_eq!(&source[syntax.options[1].name], "noCONStant");
    let Stmt::Command(body) = &*if_stmt.body else {
        panic!()
    };
    assert_eq!(&source[body.varlist.unwrap()], "reg");
    assert!(body.qualifier.is_none());
}

#[test]
fn expressions_and_missing_assignments() {
    let source = "capture scalar drop x y";
    let parsed = parse_module(source).unwrap();
    let Stmt::Command(command) = &parsed.suite()[0] else {
        panic!()
    };
    assert_eq!(&source[command.subcommand.unwrap()], "drop");
    let source = "assert _n <= _N if x > 0\ngen x\nreplace = 1\ngen y =\ncount";
    let parsed = parse_unchecked(source, ParseOptions::default());
    let stuff_stata_ast::Mod::Module(module) = parsed.syntax();
    let Stmt::Command(command) = &module.body[0] else {
        panic!()
    };
    assert!(command.varlist.is_none());
    assert_eq!(
        &source[command.expression.as_ref().unwrap().range()],
        "_n <= _N"
    );
    assert_eq!(
        &source[command.qualifier.as_ref().unwrap().range()],
        "x > 0"
    );
    assert_eq!(
        parsed
            .errors()
            .iter()
            .map(|error| error.error)
            .collect::<Vec<_>>(),
        [
            ParseErrorType::ExpectedAssignment,
            ParseErrorType::ExpectedName,
            ParseErrorType::ExpectedExpression
        ]
    );
    assert_eq!(&source[module.body.last().unwrap().range()], "count");
}

#[test]
fn expression_precedence() {
    let source = "local x = -2^3^2 + f(1, 2 * 3)";
    let parsed = parse_module(source).unwrap();
    let Stmt::Macro(node) = &parsed.suite()[0] else {
        panic!()
    };
    let Some(Expr::BinOp(sum)) = &node.expression else {
        panic!()
    };
    assert_eq!(sum.op, Operator::Add);
    let Expr::UnaryOp(unary) = &*sum.left else {
        panic!()
    };
    let Expr::BinOp(pow) = &*unary.operand else {
        panic!()
    };
    assert_eq!(pow.op, Operator::Pow);
    assert_eq!(&source[pow.left.range()], "2^3");
    let Expr::Call(call) = &*sum.right else {
        panic!()
    };
    assert_eq!(call.arguments.len(), 2);
}

#[test]
fn dynamic_prefix_and_mixed_endings() {
    let source = "\u{feff}qui `cmd' x, d\r\n`prefix' reg x\rdi \\$x \\`foo' // comment\ncount";
    let parsed = parse_module(source).unwrap();
    let [Stmt::Command(first), Stmt::Command(second), _, _] = parsed.suite().as_slice() else {
        panic!()
    };
    assert_eq!(&source[first.opaque[0]], "`cmd' x, d");
    assert_eq!(&source[second.opaque[0]], "`prefix' reg x");
    assert_eq!(parsed.tokens()[0].kind(), TokenKind::Bom);
    assert_eq!(
        parsed
            .tokens()
            .iter()
            .filter(|t| t.kind() == TokenKind::Newline)
            .map(|t| &source[t.range()])
            .collect::<Vec<_>>(),
        ["\r\n", "\r", "\n"]
    );
}

#[test]
fn protected_python() {
    let source = "python:\ntext = \"\"\"\nend\n\"\"\"\nend\ncount\n";
    let parsed = parse_module(source).unwrap();
    let [Stmt::Protected(node), Stmt::Command(_)] = parsed.suite().as_slice() else {
        panic!()
    };
    assert_eq!(node.kind, ProtectedKind::Python);
    assert_eq!(&source[node.body], "text = \"\"\"\nend\n\"\"\"\n");
    let source = "python: print('a # b') # ` literal\ncount";
    let parsed = parse_module(source).unwrap();
    let [Stmt::Protected(node), Stmt::Command(_)] = parsed.suite().as_slice() else {
        panic!()
    };
    assert_eq!(&source[node.body], " print('a # b') # ` literal");
}

#[test]
fn recovery_at_semicolon() {
    let source = "#delim ;\nreg x [pw=]; count; #delim cr\ncount";
    let parsed = parse_unchecked(source, ParseOptions::default());
    assert_eq!(parsed.errors()[0].error, ParseErrorType::ExpectedExpression);
    let stuff_stata_ast::Mod::Module(module) = parsed.syntax();
    assert_eq!(&source[module.body.last().unwrap().range()], "count");
}
