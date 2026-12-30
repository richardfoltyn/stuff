use crate::{ParseErrorType, ParseOptions, parse_module, parse_unchecked};
use ruff_text_size::Ranged;
use stuff_stata_ast::{
    BlockKind, Delimiter, Expr, Operator, ProtectedKind, Stmt,
    token::{Token, TokenKind},
};
use stuff_stata_index::Indexer;

#[test]
fn comments_join_name_fragments_without_losing_trivia() {
    let source = "pro/*a*/gram de/*b*/fine re/*c*/g\nforv/*d*/alues i = 1/2 {\ncount\n}\nen/*e*/d\ncapture pr/*f*/obit y x\ninp/*g*/ut x\n1\nend\n";
    let parsed = parse_module(source).unwrap();
    let [
        Stmt::Program(program),
        Stmt::Command(command),
        Stmt::Protected(input),
    ] = parsed.suite().as_slice()
    else {
        panic!()
    };
    assert_eq!(&source[program.keyword], "pro/*a*/gram");
    assert_eq!(&source[program.define.unwrap()], "de/*b*/fine");
    assert_eq!(&source[program.name], "re/*c*/g");
    assert_eq!(&source[program.end.unwrap()], "en/*e*/d");
    let Stmt::Block(loop_stmt) = &program.body[0] else {
        panic!()
    };
    assert_eq!(loop_stmt.kind, BlockKind::Forvalues);
    assert_eq!(&source[command.name], "pr/*f*/obit");
    assert_eq!(
        command.opaque,
        [command.name.cover(command.arguments.unwrap())]
    );
    assert_eq!(input.kind, ProtectedKind::Input);
    assert_eq!(&source[input.body], "1\n");
    let index = Indexer::from_tokens(parsed.tokens(), source);
    assert_eq!(index.comment_ranges().len(), 7);
    let reconstructed: String = parsed.tokens().iter().map(|t| &source[t.range()]).collect();
    assert_eq!(reconstructed, source);
}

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
fn conditional_macro_assignment_requires_a_value() {
    // fcollapse.ado skips this branch without weights. Stata 18 and 19
    // return r(198) when it runs. A quoted equals sign is a literal.
    for source in [
        r#"if ("`weight'" != "") loc eqsign ="#,
        "if 1 local eqsign =",
        "if 1 global EQSIGN =",
    ] {
        let error = parse_module(source).unwrap_err();
        assert_eq!(error.error, ParseErrorType::ExpectedExpression);
        assert_eq!(&source[error.range()], "=");
        parse_module(&format!("{source} \"=\"")).unwrap();
    }
}

#[test]
fn date_literals_preserve_condition_boundaries() {
    for (name, literal) in [
        ("d", "15JAN2020"),
        ("td", "1Jan2020"),
        ("td", "1jan2020"),
        ("td", "`start_date'"),
        ("td", "`c(born_date)'"),
        ("tc", "01jan2020 12:00:00.5"),
        ("tC", "01jan2020 12:00:00"),
        ("tq", "2020q1"),
        ("tq", "2020Q1"),
        ("tm", "2020m1"),
        ("tw", "2020w1"),
        ("th", "2020h1"),
    ] {
        let call = format!("{name}({literal})");
        let source =
            format!("if {call}>0 display 1\nelse if ({call}>0) count\ngenerate x={call}\n");
        let parsed = parse_module(&source).unwrap();
        let [Stmt::If(first), Stmt::If(second), Stmt::Command(command)] = parsed.suite().as_slice()
        else {
            panic!("{source}")
        };
        assert_eq!(&source[first.body.range()], "display 1");
        assert_eq!(&source[second.body.range()], "count");
        let Some(Expr::Call(expr)) = &command.assignment else {
            panic!("{source}")
        };
        let [Expr::Literal(argument)] = expr.arguments.as_slice() else {
            panic!("{source}")
        };
        assert_eq!(&source[argument.range], literal);
    }

    for source in ["if td(1Jan2020 count", "generate x=td(1Jan2020", "if td("] {
        assert!(parse_module(source).is_err(), "{source}");
    }
}

#[test]
fn hex_floats_preserve_condition_boundaries() {
    for literal in [
        "+1.8X+001",
        "-1.0X+000",
        "1.8x+001",
        "-1.0x-001",
        "+1.a000000000000X+001",
        "+0.0X-3ff",
        "+1.0000000000000X+3ff",
        "1.BEFx+F",
        "1.ax+2",
    ] {
        let source = format!("if ({literal}==3) count\nelse if {literal}>0 display 1");
        let parsed = parse_module(&source).unwrap();
        let [Stmt::If(first), Stmt::If(second)] = parsed.suite().as_slice() else {
            panic!("{source}")
        };
        assert_eq!(&source[first.body.range()], "count");
        assert_eq!(&source[second.body.range()], "display 1");
        let Some(Expr::BinOp(condition)) = &second.condition else {
            panic!("{source}")
        };
        assert_eq!(&source[condition.left.range()], literal);
        let numbers: Vec<_> = parsed
            .tokens()
            .iter()
            .filter(|t| t.kind() == TokenKind::Number)
            .map(|t| &source[t.range()])
            .collect();
        let unsigned = literal.trim_start_matches(['+', '-']);
        assert_eq!(numbers, [unsigned, "3", unsigned, "0", "1"]);
    }
}

#[test]
fn incomplete_hex_floats_and_factor_variables_keep_decimal_tokens() {
    for (text, number) in [
        ("+1.8X001", "1.8"),
        ("+1.X+001", "1."),
        ("+1.fffffp+001", "1."),
        ("1.8X+", "1.8"),
        ("1.8X+001z", "1.8"),
        ("1.8e+001", "1.8e+001"),
        ("1.x", "1."),
        ("1.x+2", "1."),
        ("1.x1", "1."),
        ("1.a", "1."),
        ("2.ax+2", "2."),
        ("0.ax+2", "0."),
        ("1.ax+400", "1."),
        ("1.ax+0001", "1."),
        ("1.aaaaaaaaaaaaaax+2", "1."),
    ] {
        let source = format!("display {text}");
        let parsed = parse_module(&source).unwrap();
        let token = parsed
            .tokens()
            .iter()
            .find(|t| t.kind() == TokenKind::Number)
            .unwrap();
        assert_eq!(&source[token.range()], number, "{source}");
    }
}

#[test]
fn time_series_qualifier_preserves_logical_structure() {
    let source = "by id (t): keep if trans_type == ${WIDOW} | ///\n    F.trans_type == ${WIDOW}\n";
    let parsed = parse_module(source).unwrap();
    let [Stmt::Command(command)] = parsed.suite().as_slice() else {
        panic!()
    };
    let Some(Expr::BinOp(condition)) = &command.qualifier else {
        panic!()
    };
    assert_eq!(condition.op, Operator::Or);
    for (term, name) in [
        (&condition.left, "trans_type"),
        (&condition.right, "F.trans_type"),
    ] {
        let Expr::BinOp(test) = term.as_ref() else {
            panic!()
        };
        assert_eq!(test.op, Operator::Equal);
        let Expr::Name(operand) = test.left.as_ref() else {
            panic!()
        };
        assert_eq!(operand.id, name);
        assert_eq!(&source[operand.range], name);
        assert!(matches!(test.right.as_ref(), Expr::Macro(_)));
    }
}

#[test]
fn time_series_names_in_assignments_and_conditional_commands() {
    for name in [
        "L.x",
        "F2.x",
        "D.x",
        "S4.x",
        "L0.x",
        "lD2s4.x",
        "F.L.x",
        "f.d2.s4.x",
        "L12.X",
        "L.x2",
        "D._foo",
        "S.école",
    ] {
        let source =
            format!("generate y={name}+1\nif {name}>.a count\nelse if ({name}<.5) display 1");
        let parsed = parse_module(&source).unwrap();
        let [Stmt::Command(command), Stmt::If(first), Stmt::If(second)] = parsed.suite().as_slice()
        else {
            panic!("{source}")
        };
        let Some(Expr::BinOp(sum)) = &command.assignment else {
            panic!("{source}")
        };
        assert_eq!(sum.op, Operator::Add);
        assert_eq!(&source[sum.left.range()], name);
        let Some(Expr::BinOp(test)) = &first.condition else {
            panic!("{source}")
        };
        assert_eq!(&source[test.left.range()], name);
        assert_eq!(&source[test.right.range()], ".a");
        assert_eq!(&source[first.body.range()], "count");
        assert_eq!(&source[second.body.range()], "display 1");
    }
}

#[test]
fn time_series_dots_are_distinct_from_numeric_literals() {
    let source = "generate a=L.x1e+2\nassert F.x!=. & F.x!=.a & D.x>.5 & S.x<1e+2\n";
    let parsed = parse_module(source).unwrap();
    let numbers: Vec<_> = parsed
        .tokens()
        .iter()
        .filter(|t| t.kind() == TokenKind::Number)
        .map(|t| &source[t.range()])
        .collect();
    assert_eq!(numbers, ["2", ".", ".a", ".5", "1e+2"]);
    let Stmt::Command(command) = &parsed.suite()[0] else {
        panic!()
    };
    let Some(Expr::BinOp(sum)) = &command.assignment else {
        panic!()
    };
    assert_eq!(&source[sum.left.range()], "L.x1e");
    assert_eq!(sum.op, Operator::Add);
}

#[test]
fn time_series_operands_require_a_static_joined_name() {
    for text in [
        "i.x",
        "label.x",
        "L.2",
        "L.",
        "L. x",
        "L .x",
        "L.`x'",
        "L.x`i'",
        "F.${name}",
        "L.x.y",
        "D.x(1)",
        "F.x[1]",
    ] {
        let source = format!("generate y={text}+1");
        let parsed = parse_module(&source).unwrap();
        let Stmt::Command(command) = &parsed.suite()[0] else {
            panic!()
        };
        assert!(
            matches!(command.assignment, Some(Expr::Opaque(_))),
            "{source}"
        );
    }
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
fn python_end_must_stand_alone_in_column_zero() {
    for (header, body) in [
        (
            "python:",
            "def f():\n    end = 1\n    end\n    return end\n",
        ),
        ("python", "if True:\n\tend\n"),
        (
            "python:",
            "end // comment\nend /* comment */\nend # comment\n",
        ),
    ] {
        let source = format!("{header}\n{body}end   \ncount\n");
        let parsed = parse_module(&source).unwrap();
        let [Stmt::Protected(block), Stmt::Command(next)] = parsed.suite().as_slice() else {
            panic!("{source}")
        };
        assert_eq!(&source[block.body], body);
        assert_eq!(&source[block.end.unwrap()], "end");
        assert_eq!(&source[next.name], "count");
    }

    let body = "\nend = 1;end\n    end;\n";
    let source = format!("#delimit ;\npython:;{body}end;\ncount;");
    let parsed = parse_module(&source).unwrap();
    let [
        Stmt::Directive(_),
        Stmt::Protected(block),
        Stmt::Command(next),
    ] = parsed.suite().as_slice()
    else {
        panic!("{source}")
    };
    assert_eq!(&source[block.body], body);
    assert_eq!(&source[next.name], "count");
}

#[test]
fn python_triple_quoted_strings_respect_escaped_quotes() {
    for value in [
        r#""""hello \"""
end
""""#,
        r#""""\"\"\"
end
""""#,
        r"'''\'''
end
'''",
        r#"r"""\"""
end
""""#,
        r#""""\\""""#,
        r#"r"""\\""""#,
    ] {
        let body = format!("s = {value}\n");
        let source = format!("python:\n{body}end\ncount\n");
        let parsed = parse_module(&source).unwrap();
        let index = Indexer::from_tokens(parsed.tokens(), &source);
        let [range] = index.protected_ranges() else {
            panic!("{source}")
        };
        assert_eq!(&source[*range], body);
    }
}

#[test]
fn inline_languages_protect_continued_lines() {
    for (header, tail, kind) in [
        (
            "python: x = len('a') +",
            "    len('\"')",
            ProtectedKind::Python,
        ),
        ("python:", "    x = '\"'", ProtectedKind::Python),
        (
            "python: x = 1 # don't stop",
            "    ignored",
            ProtectedKind::Python,
        ),
        ("mata:", "    x = \"a\"", ProtectedKind::Mata),
        (r#"mata: x = "C:\" +"#, "    gen", ProtectedKind::Mata),
        (
            r#"mata: x = `"inner `"nested"' " /// literal"' +"#,
            "    gen",
            ProtectedKind::Mata,
        ),
    ] {
        let source = format!("{header} ///\r\n{tail} // comment\r\ncount");
        let parsed = parse_module(&source).unwrap();
        let [Stmt::Protected(node), Stmt::Command(_)] = parsed.suite().as_slice() else {
            panic!()
        };
        assert_eq!(node.kind, kind);
        assert!(node.end.is_none());
        let index = Indexer::from_tokens(parsed.tokens(), &source);
        assert_eq!(&source[*index.protected_ranges().last().unwrap()], tail);
        let comments: Vec<_> = parsed
            .tokens()
            .iter()
            .filter(|t| t.kind().is_comment())
            .map(|t| (t.kind(), &source[t.range()]))
            .collect();
        assert_eq!(
            comments,
            [
                (TokenKind::Continuation, "///"),
                (TokenKind::Comment, "// comment")
            ]
        );
    }

    for header in ["mata: ///\n    /* comment */", "mata: // comment"] {
        let source = format!("{header}\nx = 1\nend\ncount");
        let parsed = parse_module(&source).unwrap();
        let [Stmt::Protected(node), Stmt::Command(_)] = parsed.suite().as_slice() else {
            panic!()
        };
        assert_eq!(&source[node.body], "x = 1\n");
        assert_eq!(&source[node.end.unwrap()], "end");
    }
}

#[test]
fn embedded_quotes_preserve_statement_boundaries() {
    for (language, value) in [
        ("mata", r#""C:\""#),
        ("mata", r#"`"inner " tail"'"#),
        ("python", r#""C:\\\"""#),
    ] {
        let source = format!("#delimit ;\n{language}: x = {value};\ndisplay \"ok\";");
        let parsed = parse_module(&source).unwrap();
        let [Stmt::Directive(_), Stmt::Protected(node), next] = parsed.suite().as_slice() else {
            panic!("{source}")
        };
        assert_eq!(&source[node.body], format!(" x = {value}"));
        assert_eq!(&source[next.range()], "display \"ok\"");
    }

    let source = "mata:\nx = `\"inner \" /// literal\"'\nend\ncount";
    let parsed = parse_module(source).unwrap();
    let [Stmt::Protected(node), Stmt::Command(_)] = parsed.suite().as_slice() else {
        panic!()
    };
    assert_eq!(&source[node.end.unwrap()], "end");
}

#[test]
fn inline_python_distinguishes_floor_division_from_stata_comments() {
    let source = "python: x = 5 // 2\npython: x = 5//2\npython: print(' /// ')\n";
    let parsed = parse_module(source).unwrap();
    let index = Indexer::from_tokens(parsed.tokens(), source);
    let bodies: Vec<_> = index
        .protected_ranges()
        .iter()
        .map(|&r| &source[r])
        .collect();
    assert_eq!(bodies, [" x = 5", " x = 5//2", " print(' /// ')"]);
}

#[test]
fn recovery_at_semicolon() {
    let source = "#delim ;\nreg x [pw=]; count; #delim cr\ncount";
    let parsed = parse_unchecked(source, ParseOptions::default());
    assert_eq!(parsed.errors()[0].error, ParseErrorType::ExpectedExpression);
    let stuff_stata_ast::Mod::Module(module) = parsed.syntax();
    assert_eq!(&source[module.body.last().unwrap().range()], "count");
}

#[test]
fn subscripts_and_weights() {
    for name in ["aw", "fw", "iw", "pw", "weight", "pweight"] {
        let source = format!("generate y = x[{name}] + 1");
        let parsed = parse_module(&source).unwrap();
        let Stmt::Command(command) = &parsed.suite()[0] else {
            panic!()
        };
        assert!(command.weights.is_empty() && command.opaque.is_empty());
        let Some(Expr::BinOp(sum)) = &command.assignment else {
            panic!()
        };
        assert_eq!(&source[sum.range], format!("x[{name}] + 1"));
        let Expr::Subscript(indexed) = &*sum.left else {
            panic!()
        };
        assert_eq!(&source[indexed.value.range()], "x");
        assert_eq!(&source[indexed.slice.range()], name);
    }

    let source = "su x if x[pw] > 0 [aw=w[1]]";
    let parsed = parse_module(source).unwrap();
    let Stmt::Command(command) = &parsed.suite()[0] else {
        panic!()
    };
    assert_eq!(
        &source[command.qualifier.as_ref().unwrap().range()],
        "x[pw] > 0"
    );
    assert_eq!(command.weights.len(), 1);
    assert_eq!(&source[command.weights[0].names[0]], "aw");
    assert_eq!(
        &source[command.weights[0].expression.as_ref().unwrap().range()],
        "w[1]"
    );
    for invalid in ["g y = x[pw] +", "ge y =", "su y [aw=]"] {
        assert_eq!(
            parse_module(invalid).unwrap_err().error,
            ParseErrorType::ExpectedExpression
        );
    }
}

#[test]
fn subscript_in_single_line_if() {
    let source = "if (x[1] == 1) display 1234\nif x[_n - 1] g flag = 1";
    let parsed = parse_module(source).unwrap();
    for (stmt, condition, body) in [
        (&parsed.suite()[0], "(x[1] == 1)", "display 1234"),
        (&parsed.suite()[1], "x[_n - 1]", "g flag = 1"),
    ] {
        let Stmt::If(node) = stmt else { panic!() };
        assert_eq!(&source[node.condition.as_ref().unwrap().range()], condition);
        assert_eq!(&source[node.body.range()], body);
    }
    assert!(parse_module("if (x[1] == 1)").is_err());
}

#[test]
fn zero_prefixed_flags_preserve_the_condition_and_expose_the_body() {
    for (keyword, test) in [
        ("if", "(0`flag')"),
        ("else if", "(0`r(N)')"),
        ("if", "(`done'  | 0`.`item'.ready')"),
        ("if", "(0`which`step'')"),
    ] {
        let source = format!("{keyword} {test} ///\r\n    local value = 2+3\r\ncount");
        let parsed = parse_module(&source).unwrap();
        let [Stmt::If(branch), next] = parsed.suite().as_slice() else {
            panic!("{source}")
        };
        let Some(Expr::Opaque(condition)) = &branch.condition else {
            panic!("{source}")
        };
        assert_eq!(&source[condition.range], test);
        assert_eq!(&source[branch.body.range()], "local value = 2+3");
        assert_eq!(&source[next.range()], "count");
    }

    for invalid in [
        "if (0`flag')",
        "if (0`flag' count",
        "if (0`flag' + ) count",
        "if (0`flag') local value =",
        "if (0`flag') generate score =",
        "if (0`flag') display = \"unfinished",
    ] {
        assert!(parse_module(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn matrix_subscript_preserves_both_indices() {
    let source = "if A[rownumb(A, \"x\"), 2] == 1 local result 1";
    let parsed = parse_module(source).unwrap();
    let Stmt::If(node) = &parsed.suite()[0] else {
        panic!()
    };
    let Some(Expr::BinOp(condition)) = &node.condition else {
        panic!()
    };
    let Expr::Subscript(indexed) = &*condition.left else {
        panic!()
    };
    assert_eq!(&source[indexed.slice.range()], "rownumb(A, \"x\")");
    assert_eq!(&source[indexed.column.as_ref().unwrap().range()], "2");
    assert_eq!(&source[node.body.range()], "local result 1");
}

#[test]
fn literal_prefixes_open_blocks_but_runtime_macros_might_not() {
    let source = "novarabbrev {\ncapture break noisily {\ncount\n}\n}\n";
    let parsed = parse_module(source).unwrap();
    let [Stmt::Block(outer)] = parsed.suite().as_slice() else {
        panic!()
    };
    let [Stmt::Block(inner)] = outer.body.as_slice() else {
        panic!()
    };
    assert_eq!(outer.kind, BlockKind::Prefix);
    assert_eq!(inner.kind, BlockKind::Prefix);
    assert_eq!(&source[outer.prefixes[0].name], "novarabbrev");
    assert_eq!(&source[inner.prefixes[1].name], "break");
    assert_eq!(&source[inner.body[0].range()], "count");
    for source in [
        "novarabbrev {\ncount",
        "capture break noisily {\ncount",
        "capture `modifier' {\ncount\n}",
        "`loop' {\ncount\n}",
        "local text : word 1 of `list' {\ncount\n}",
    ] {
        assert!(parse_module(source).is_err(), "{source}");
    }
}

#[test]
fn byobs_owns_the_closing_qualifiers_and_protects_its_body() {
    let body =
        "  * note\r\n  update y = x + ///\r\n    3\r\n  score z = b, missval(0)\r\n  `extra'\r\n";
    for qualifier in [
        "",
        " if x > 2",
        " in 2/3",
        " if inrange(x, 1, 3) in 2/3",
        " in 1/2 if x",
    ] {
        let source = format!("quietly _byobs {{\r\n{body}}}{qualifier}\r\ncount");
        let parsed = parse_module(&source).unwrap();
        let [Stmt::Protected(group), next] = parsed.suite().as_slice() else {
            panic!()
        };
        assert_eq!(group.kind, ProtectedKind::Byobs);
        assert_eq!(&source[group.header], "quietly _byobs {");
        assert_eq!(&source[group.body], body);
        assert_eq!(&source[group.end.unwrap()], format!("}}{qualifier}"));
        assert_eq!(&source[next.range()], "count");
        let [token] = parsed.tokens().in_range(group.body) else {
            panic!()
        };
        assert_eq!(token.kind(), TokenKind::Protected);
        let reconstructed: String = parsed.tokens().iter().map(|t| &source[t.range()]).collect();
        assert_eq!(reconstructed, source);
    }
    parse_module("_byobs {\nupdate y = L.x\n} if t > 1").unwrap();
    for tail in [
        "update y = x\n} invalid",
        "update y = x\n} if",
        "update y = x\n} if x >",
        "update y = x\n} if (x",
        "update y = x\n} in 2/",
        "update y = x\n} if x if y",
        "update y = x\n} if x, option",
        "update y = x\n} if 1 display 3",
        "update y = x\n} in 1 count",
        "update y = x",
        "update y =\n}",
        "update = 6\n}",
        "update y 6\n}",
        "update y = 4 x\n}",
        "score y =\n}",
        "score = b\n}",
        "score y b\n}",
        "update y = `name\n}",
        "generate z = 1\n}",
    ] {
        assert!(
            parse_module(&format!("_byobs {{\n{tail}")).is_err(),
            "{tail}"
        );
    }
    assert!(parse_module("quietly {\ncount\n} if x").is_err());
}

#[test]
fn program_documentation_after_exit_is_unread() {
    let tail = "\r\n  program notes\r\n}\r\ndisplay \"unfinished\r\nEND";
    let source = format!("program define example\r\nend\r\nexit // notes\r\n{tail}");
    let parsed = parse_module(&source).unwrap();
    let [Stmt::Program(_), Stmt::Protected(notes)] = parsed.suite().as_slice() else {
        panic!()
    };
    assert_eq!(notes.kind, ProtectedKind::Exit);
    assert_eq!(notes.prefixes, []);
    assert_eq!(&source[notes.header], "exit");
    assert_eq!(&source[notes.body], tail);
    let token = parsed.tokens().last().unwrap();
    assert_eq!(token.kind(), TokenKind::Protected);
    assert_eq!(token.range(), notes.body);

    let source = format!("program define helper\nend\nversion 17\nmata:\nx = 2\nend\nexit\n{tail}");
    let parsed = parse_module(&source).unwrap();
    let Some(Stmt::Protected(notes)) = parsed.suite().last() else {
        panic!()
    };
    assert_eq!(notes.kind, ProtectedKind::Exit);
    assert_eq!(&source[notes.body], tail);

    let parsed = parse_module("program define helper\nend\nexit\n \n").unwrap();
    assert!(matches!(parsed.suite().last(), Some(Stmt::Command(_))));

    for source in [
        "program define example\nexit\n}",
        "program define example\nEND",
        "program define example\nend\nif 0 exit\n}",
        "program define example\nend\nif 0 {\nexit\n}\n}",
        "program define example\nend\ncapture exit\n}",
        "program define example\nend\nexit `status'\n}",
        "program define example\nend\nexit ///\ninvalid\n}",
        "program define example\nend\nexit_handler\n}",
        "mata:\nx = 2\nend\nexit\n}",
        "program define example\nend\nmata: x = 2\nexit\n}",
        "display 1\nexit\n}",
    ] {
        assert!(parse_module(source).is_err(), "{source}");
    }
}

#[test]
fn standalone_comment_can_extend_to_eof() {
    let tail = "/* Old code\r\nprogram define stale\r\nend\r\n\r\n";
    let source = format!("program define p\r\nend\r\n\r\n{tail}");
    let parsed = parse_module(&source).unwrap();
    assert!(matches!(parsed.suite().as_slice(), [Stmt::Program(_)]));
    let last = parsed.tokens().last().unwrap();
    assert_eq!(last.kind(), TokenKind::BlockCommentToEof);
    assert_eq!(&source[last.range()], tail);
    for source in [
        "display 1 /* unfinished",
        "program define p\nend /* unfinished",
        "display 1 ///\n/* unfinished",
        "#delimit ;\ndisplay 1;\n/* unfinished",
    ] {
        assert_eq!(
            parse_module(source).unwrap_err().error,
            ParseErrorType::UnterminatedComment,
            "{source}"
        );
    }
    assert_eq!(
        parse_module("program define p\n/* disabled\nend")
            .unwrap_err()
            .error,
        ParseErrorType::ExpectedEnd
    );
}

#[test]
fn slash_comments_require_space_after_block_comments() {
    for (source, expected) in [
        ("/* c */// comment", TokenKind::Operator),
        ("/* c *////", TokenKind::Operator),
        ("display 1 /*c*/// comment", TokenKind::Operator),
        ("/* c */ // comment", TokenKind::Comment),
        ("/* c */ ///\ncount", TokenKind::Continuation),
        ("/* c */* star comment", TokenKind::StarComment),
        ("/* c */#delimit ;", TokenKind::Directive),
        ("#delimit ;\ndisplay \"a\";// comment", TokenKind::Comment),
    ] {
        let parsed = parse_unchecked(source, ParseOptions::default());
        let token = parsed
            .tokens()
            .iter()
            .skip_while(|t| !matches!(t.kind(), TokenKind::BlockComment | TokenKind::Semicolon))
            .skip(1)
            .find(|t| t.kind() != TokenKind::Whitespace)
            .unwrap();
        assert_eq!(token.kind(), expected, "{source}");
    }
}

#[test]
fn star_comments_cover_whole_logical_lines() {
    for comment in [
        "* disabled /// with a note\r\ngenerate y =",
        "* disabled ///\n///\ngenerate y =",
        "* before /*\n/* nested */\ngenerate x =\n*/ after",
        "* before /* hidden */ ///\nend",
    ] {
        let source = format!("{comment}\ncount");
        let parsed = parse_module(&source).unwrap();
        let index = Indexer::from_tokens(parsed.tokens(), &source);
        assert_eq!(parsed.tokens()[0].kind(), TokenKind::StarComment);
        assert_eq!(index.comment_ranges().len(), 1);
        assert_eq!(&source[index.comment_ranges()[0]], comment);
        assert_eq!(parsed.suite().len(), 1);
        assert_eq!(&source[parsed.suite()[0].range()], "count");
    }
    for comment in [
        "* attached///",
        "* before /* hidden *////",
        "* // /// /*",
        "* \" /// /*\"",
        "* `\"a \" /// /*\"'",
    ] {
        let source = format!("{comment}\ngenerate y =");
        let error = parse_module(&source).unwrap_err();
        assert_eq!(error.error, ParseErrorType::ExpectedExpression);
    }
    let error = parse_module("* unclosed /*\ncount").unwrap_err();
    assert_eq!(error.error, ParseErrorType::UnterminatedComment);
}

#[test]
fn short_delimiter_directives() {
    let source = "#d ;\nlocal x =\n1; count;\n#de cr\ncount\ncount";
    let parsed = parse_module(source).unwrap();
    let [
        Stmt::Directive(start),
        Stmt::Macro(value),
        Stmt::Command(_),
        Stmt::Directive(end),
        Stmt::Command(_),
        Stmt::Command(_),
    ] = parsed.suite().as_slice()
    else {
        panic!()
    };
    assert_eq!(start.delimiter, Delimiter::Semicolon);
    assert_eq!(end.delimiter, Delimiter::Cr);
    assert_eq!(&source[value.range], "local x =\n1");
    assert_eq!(
        parse_module("#d x").unwrap_err().error,
        ParseErrorType::InvalidDelimiter
    );
}

#[test]
fn bare_delimiter_and_terminated_cr() {
    for (header, footer) in [
        ("#delimit", "#delimit cr;"),
        ("#d", "#delimit cr ;"),
        ("#de // switch", "#delimit cr /* c */ ;"),
        ("#delimit /* c */ ;", "#delimit /* c */ cr"),
        ("#delimit /* c */", "#d cr /* c */"),
        ("# /* c */ delimit ;", "#d /* nested /* c */\n */ cr ;"),
        ("#d /* c */ // switch", "#d cr ; // reset"),
    ] {
        let source = format!("{header}\ndisplay 1\n+ 2;\n{footer}\ncount\ncount");
        let parsed = parse_module(&source).unwrap();
        let [
            Stmt::Directive(start),
            Stmt::Command(display),
            Stmt::Directive(end),
            Stmt::Command(_),
            Stmt::Command(_),
        ] = parsed.suite().as_slice()
        else {
            panic!()
        };
        assert_eq!(start.delimiter, Delimiter::Semicolon);
        assert_eq!(end.delimiter, Delimiter::Cr);
        assert_eq!(&source[display.range], "display 1\n+ 2");
    }
}

#[test]
fn malformed_directives_keep_the_previous_delimiter() {
    for invalid in [
        "#d x",
        "#delimit crx",
        "#d cr; extra",
        "#d ; extra",
        "#d ;;",
        "#d /* c */// text",
    ] {
        for (prefix, delimiter) in [("", Delimiter::Cr), ("#d ;\n", Delimiter::Semicolon)] {
            let source = format!("{prefix}{invalid}\n");
            let parsed = parse_unchecked(&source, ParseOptions::default());
            assert_eq!(
                parsed.errors()[0].error,
                ParseErrorType::InvalidDelimiter,
                "{source}"
            );
            let stuff_stata_ast::Mod::Module(module) = parsed.syntax();
            let Some(Stmt::Directive(directive)) = module.body.last() else {
                panic!("{source}");
            };
            assert_eq!(directive.delimiter, delimiter, "{source}");
        }
    }
    for source in ["# /* unclosed", "#delimit /* unclosed", "#d cr /* unclosed"] {
        assert_eq!(
            parse_module(source).unwrap_err().error,
            ParseErrorType::UnterminatedComment
        );
    }
}

#[test]
fn standalone_modifiers_preserve_return_code_idioms() {
    for modifier in [
        "capture",
        "capture noisily",
        "capture quietly",
        "quietly capture",
        "capture:",
        "cap noi",
        "quietly",
        "nobreak",
        "version 15:",
        "version `required_version': qui",
        "version 15, user: quietly",
        "version 15: qui/*note*/etly",
        "capture version 15: noisily",
    ] {
        let source = format!("{modifier}\ndisplay _rc");
        let parsed = parse_module(&source).unwrap();
        let [Stmt::Command(command), Stmt::Command(display)] = parsed.suite().as_slice() else {
            panic!()
        };
        assert_eq!(&source[command.range], modifier);
        assert_eq!(&source[display.range], "display _rc");
    }
    for incomplete in [
        "by x:",
        "version :",
        "version : qui",
        "version foo:",
        "version , user: qui",
        "version 15: by x:",
    ] {
        assert_eq!(
            parse_module(incomplete).unwrap_err().error,
            ParseErrorType::ExpectedCommand,
            "{incomplete}"
        );
    }
}

#[test]
fn conditional_data_keeps_only_unambiguous_prefixes() {
    let source = "qui if `x'y cap input x\n1\nend";
    let parsed = parse_module(source).unwrap();
    let [Stmt::Protected(node)] = parsed.suite().as_slice() else {
        panic!()
    };
    assert!(node.ambiguous);
    let [prefix] = node.prefixes.as_slice() else {
        panic!()
    };
    assert_eq!(&source[prefix.name], "qui");
    assert_eq!(
        &source[node.unprefixed_range()],
        " if `x'y cap input x\n1\nend"
    );
}

#[test]
fn conditional_data_uses_protected_statement_boundaries() {
    for head in [
        "if 1 input",
        "if 1 quietly inp",
        "else if 1 inpu",
        "if 1 if 1 inp",
    ] {
        let source = format!("{head} str10 name\nsum\n* data\nend\ncount");
        let parsed = parse_module(&source).unwrap();
        let [Stmt::If(branch), Stmt::Command(count)] = parsed.suite().as_slice() else {
            panic!()
        };
        assert_eq!(
            &source[branch.range],
            source.strip_suffix("\ncount").unwrap()
        );
        assert_eq!(&source[count.name], "count");
        let index = Indexer::from_tokens(parsed.tokens(), &source);
        assert_eq!(index.protected_ranges().len(), 1);
        assert_eq!(&source[index.protected_ranges()[0]], "sum\n* data\n");
        assert!(index.comment_ranges().is_empty());
    }
    assert_eq!(
        parse_module("input x\n").unwrap_err().error,
        ParseErrorType::ExpectedEnd
    );
}

#[test]
fn braced_mata_under_semicolon_delimiters() {
    for (header, body, end) in [
        ("mata {", "\n    x = 1;\n    y = 2;\n", "};"),
        ("quietly mata {", "\n    x = 1;\n    y = 2\n", "}"),
        ("m {", " x = 1; y = 2; ", "};"),
        (
            "if 1 quietly mata {",
            "\n    if (1) {\n        gen = 42;\n    }\n    y = 2\n",
            "}",
        ),
    ] {
        let source = format!("#delimit ;\n{header}{body}{end}\ndisplay 1;");
        let parsed = parse_module(&source).unwrap();
        let [Stmt::Directive(_), block, Stmt::Command(next)] = parsed.suite().as_slice() else {
            panic!("{source}")
        };
        assert_eq!(&source[block.range()], format!("{header}{body}}}"));
        assert_eq!(&source[next.range], "display 1");
        let index = Indexer::from_tokens(parsed.tokens(), &source);
        let [range] = index.protected_ranges() else {
            panic!("{source}")
        };
        assert_eq!(&source[*range], body);
        assert_eq!(index.statement_ranges().last(), Some(&next.range));
    }
    parse_module("#delimit ;\nmata {\nx = 1;\n}").unwrap();
    assert_eq!(
        parse_module("#delimit ;\nmata {\nx = 1\n}\ndisplay 1;")
            .unwrap_err()
            .error,
        ParseErrorType::MissingSemicolon
    );
}

#[test]
fn unbraced_mata_under_semicolon_delimiters() {
    for (header, end, marker) in [
        ("mata:;", "end", "end"),
        ("mata;", "end mata", "end mata"),
        ("m:;", "end;", "end"),
        ("m;", "end mata;", "end mata"),
        ("m:;", "end /* comment */", "end"),
        ("m;", "end // comment", "end"),
    ] {
        let source = format!("#delimit ;\n{header}\nx = 1\n{end}\n#delimit cr\ncount");
        let parsed = parse_module(&source).unwrap();
        let [
            Stmt::Directive(_),
            Stmt::Protected(block),
            Stmt::Directive(_),
            Stmt::Command(next),
        ] = parsed.suite().as_slice()
        else {
            panic!("{source}")
        };
        assert_eq!(&source[block.end.unwrap()], marker);
        assert_eq!(&source[next.name], "count");
    }
    parse_module("#delimit ;\nmata:;\nx = 1\nend\nif 1 {;\n display 1;\n};").unwrap();
    for end in ["end", "end\n", "end mata", "end mata\n"] {
        parse_module(&format!("#delimit ;\nmata:;\nx = 1\n{end}")).unwrap();
    }
    assert_eq!(
        parse_module("#delimit ;\ninput x;\n1\nend\n")
            .unwrap_err()
            .error,
        ParseErrorType::MissingSemicolon
    );
}

#[test]
fn mata_comments_and_block_terminators() {
    for (header, end) in [
        ("mata {", "}"),
        ("if 1 quietly mata {", "}"),
        ("mata", "end mata"),
        ("if 1 mata:", "end"),
        ("qui m:", "/* close */ end"),
    ] {
        let source = format!("{header}\nif (1) {{\nsum = 42\n}}\nsum\n{end}\ncount");
        let parsed = parse_module(&source).unwrap();
        let [block, Stmt::Command(count)] = parsed.suite().as_slice() else {
            panic!()
        };
        assert_eq!(
            &source[block.range()],
            source.strip_suffix("\ncount").unwrap()
        );
        assert_eq!(&source[count.name], "count");
        let index = Indexer::from_tokens(parsed.tokens(), &source);
        assert_eq!(index.protected_ranges().len(), 1);
        assert!(source[index.protected_ranges()[0]].contains("sum = 42\n}\nsum\n"));
    }
    for header in ["mata:", "quietly m:", "if 1 mata:"] {
        let source = format!("{header} 1 + /*\r\n/* nested */\r\n*/ 2\r\ncount");
        let parsed = parse_module(&source).unwrap();
        let index = Indexer::from_tokens(parsed.tokens(), &source);
        assert_eq!(
            &source[index.protected_ranges()[0]],
            " 1 + /*\r\n/* nested */\r\n*/ 2"
        );
        assert!(index.comment_ranges().is_empty());
        assert_eq!(parsed.suite().len(), 2);
    }
    for source in [
        "mata {\nsum\n",
        "mata:\n/* end\nsum\n",
        "mata: 1 + /*\nsum\n",
    ] {
        assert!(parse_module(source).is_err());
    }
}

#[test]
fn frame_blocks_and_colon_prefixes() {
    let source = "frame create data\nframe data {\n    frame `name' {\n        count\n    }\n}\nframe data: count";
    let parsed = parse_module(source).unwrap();
    let [
        Stmt::Command(create),
        Stmt::Block(outer),
        Stmt::Command(single),
    ] = parsed.suite().as_slice()
    else {
        panic!()
    };
    assert_eq!(create.prefixes.as_slice(), &[]);
    assert_eq!(outer.kind, BlockKind::Prefix);
    assert_eq!(&source[outer.prefixes[0].arguments.unwrap()], "data");
    let Stmt::Block(inner) = &outer.body[0] else {
        panic!()
    };
    assert_eq!(&source[inner.prefixes[0].arguments.unwrap()], "`name'");
    assert_eq!(&source[inner.body[0].range()], "count");
    assert_eq!(&source[single.prefixes[0].range], "frame data:");
    assert_eq!(
        parse_module("frame data {\ncount").unwrap_err().error,
        ParseErrorType::ExpectedClosingBrace
    );
}

#[test]
fn abbreviated_protected_commands() {
    for (header, expected) in [
        ("inp x", ProtectedKind::Input),
        ("inpu x", ProtectedKind::Input),
        ("m:", ProtectedKind::Mata),
        ("m: /* comment */", ProtectedKind::Mata),
        ("quietly m", ProtectedKind::Mata),
    ] {
        let source = format!("{header}\ngenerate x =\nend\ncount");
        let parsed = parse_module(&source).unwrap();
        let [Stmt::Protected(block), Stmt::Command(_)] = parsed.suite().as_slice() else {
            panic!()
        };
        assert_eq!(block.kind, expected);
        assert_eq!(&source[block.body], "generate x =\n");
        assert_eq!(&source[block.end.unwrap()], "end");
    }
    let source =
        "m: /* comment */ x = y'\nif 1 cap m: f()\nma list\nmat list A\nlocal m: word 1 of a b";
    let parsed = parse_module(source).unwrap();
    let [
        Stmt::Protected(inline),
        Stmt::If(branch),
        Stmt::Command(_),
        Stmt::Command(_),
        Stmt::Macro(_),
    ] = parsed.suite().as_slice()
    else {
        panic!()
    };
    assert_eq!(&source[inline.body], " /* comment */ x = y'");
    assert!(matches!(*branch.body, Stmt::Protected(_)));
    let index = Indexer::from_tokens(parsed.tokens(), source);
    assert_eq!(index.protected_ranges().len(), 2);
    assert_eq!(index.protected_ranges()[0], inline.body);
}

#[test]
fn m_as_prefix_argument_is_not_mata() {
    for prefix in ["by m", "by group m", "frame m", "quietly frame m"] {
        let source = format!("{prefix}: su x [aw=w]");
        let parsed = parse_module(&source).unwrap();
        let Stmt::Command(command) = &parsed.suite()[0] else {
            panic!()
        };
        assert_eq!(&source[command.name], "su");
        assert_eq!(&source[command.weights[0].range], "[aw=w]");
        assert!(
            !parsed
                .tokens()
                .iter()
                .any(|token| token.kind() == TokenKind::Protected)
        );
    }
    for prefix in [
        "if 1 frame m",
        "if 1 bysort m",
        "else if (x[1]) quietly frame m",
    ] {
        let source = format!("{prefix}: g x =");
        assert_eq!(
            parse_module(&source).unwrap_err().error,
            ParseErrorType::ExpectedExpression
        );
    }
}

#[test]
fn dynamic_weight_declarations_are_opaque() {
    for source in [
        "syntax [pw`suffix']",
        "syntax [aw $OTHER/]",
        "syntax [fw unknown]",
    ] {
        let parsed = parse_module(source).unwrap();
        let Stmt::Command(command) = &parsed.suite()[0] else {
            panic!()
        };
        assert_eq!(command.weights.len(), 0);
        assert_eq!(&source[command.opaque[0]], &source[7..]);
    }
}

#[test]
fn abbreviated_heads_and_local_option_spans() {
    let source = "pr de demo\nsyntax [, Detail]\nend\ndemo, det\nbyso id: n la de key 1 yes, a\nqui`suffix' sum x\nla var`suffix' x\n";
    let parsed = parse_module(source).unwrap();
    let [
        Stmt::Program(p),
        Stmt::Command(call),
        Stmt::Command(label),
        Stmt::Command(dynamic),
        Stmt::Command(sub),
    ] = parsed.suite().as_slice()
    else {
        panic!()
    };
    assert_eq!(&source[p.keyword], "pr");
    assert_eq!(&source[p.define.unwrap()], "de");
    assert_eq!(&source[p.name], "demo");
    assert_eq!(&source[call.options[0].name], "det");
    assert_eq!(&source[label.prefixes[0].name], "byso");
    assert_eq!(&source[label.prefixes[1].name], "n");
    assert_eq!(&source[label.name], "la");
    assert_eq!(&source[label.subcommand.unwrap()], "de");
    assert_eq!(&source[label.options[0].name], "a");
    assert_eq!(dynamic.prefixes, []);
    assert_eq!(&source[dynamic.name], "qui`suffix'");
    assert!(sub.subcommand.is_none());
}

#[test]
fn plugin_declarations_do_not_consume_a_program_body() {
    for header in [
        "capture program `handle', plugin using(\"`path'\")",
        "program p using \"f.plugin\", plugin",
        "capture program define p using \"f.plugin\", plug",
        "program p, `opts' plugin",
        "program p using `\"`path'\"', `opts' plugin",
        "program define p, plug",
        "pr p, rclass plugi",
        "program p, using(plugin) plug/*note*/in",
    ] {
        let source = format!("{header}\ndisplay 1");
        let parsed = parse_module(&source).unwrap();
        let [Stmt::Program(plugin), Stmt::Command(next)] = parsed.suite().as_slice() else {
            panic!("{header}");
        };
        assert_eq!(&source[plugin.range], header);
        assert_eq!(plugin.body.len(), 0);
        assert!(plugin.end.is_none());
        assert_eq!(&source[next.name], "display");
    }
    for header in [
        "program plugin, rclass",
        "program demo, properties(plugin)",
        "program p, plu",
        "program p, pluginx",
        "program p, plug`suffix'",
        "program p, `prefix'plugin",
        "program p, plugin(arg)",
        "program p using f.plugin, rclass",
        "program p using (f, plugin), properties([plugin])",
    ] {
        assert_eq!(
            parse_module(header).unwrap_err().error,
            ParseErrorType::ExpectedEnd,
            "{header}"
        );
    }
    let source = "program define p, properties(plugin)\ndisplay \"inside\"\nend";
    let parsed = parse_module(source).unwrap();
    let [Stmt::Program(program)] = parsed.suite().as_slice() else {
        panic!()
    };
    assert!(matches!(program.body.as_slice(), [Stmt::Command(_)]));
    assert_eq!(&source[program.end.unwrap()], "end");
    assert_eq!(
        parse_module("program p, plugin using(foo")
            .unwrap_err()
            .error,
        ParseErrorType::UnbalancedDelimiter
    );
}

#[test]
fn stray_program_brace_is_diagnosed_without_losing_the_next_program() {
    // Stata accepts this definition but reports r(199) when the helper runs.
    let source = "program helper\nforeach i in item {\ndisplay 1\n}\ndisplay 2\n}\nend\nprogram next\ncount\nend";
    let parsed = parse_unchecked(source, ParseOptions::default());
    let [error] = parsed.errors() else { panic!() };
    assert_eq!(error.error, ParseErrorType::UnexpectedClosingBrace);
    assert_eq!(&source[error.range()], "}");
    assert_eq!(error.start().to_usize(), source.rfind('}').unwrap());
    let stuff_stata_ast::Mod::Module(module) = parsed.syntax();
    let [Stmt::Program(helper), Stmt::Program(next)] = module.body.as_slice() else {
        panic!()
    };
    assert_eq!(&source[helper.end.unwrap()], "end");
    assert_eq!(&source[next.name], "next");
}

#[test]
fn legacy_percent_references_follow_the_program_version() {
    let condition = "_b[%`_%_index] == 2";
    let source = format!(
        "program define demo\nversion 3.1\nif {condition} {{\ndisplay %_index\n}}\nend\ncount"
    );
    let parsed = parse_module(&source).unwrap();
    let [Stmt::Program(program), next] = parsed.suite().as_slice() else {
        panic!()
    };
    let Stmt::Block(block) = &program.body[1] else {
        panic!()
    };
    assert_eq!(
        &source[block.condition.as_ref().unwrap().range()],
        condition
    );
    assert_eq!(&source[next.range()], "count");
    let macros: Vec<_> = parsed
        .tokens()
        .iter()
        .filter(|t| t.kind() == TokenKind::LocalMacro)
        .map(|t| &source[t.range()])
        .collect();
    assert_eq!(macros, ["%`_%_index", "%_index"]);

    for prefix in [
        "version 3.2",
        "version 7",
        "version 3\nversion 18",
        "program define earlier\nversion 3\nend",
    ] {
        let source = format!("{prefix}\ndisplay {condition}");
        assert_eq!(
            parse_module(&source).unwrap_err().error,
            ParseErrorType::UnterminatedMacro
        );
    }
    assert!(parse_module("version 3\ndisplay `missing").is_err());
}

#[test]
fn compact_legacy_conditions_and_ignored_closing_text_stay_in_place() {
    let source = "version 7\nwhile i < 3 { local i = `i' + 1 }\nif scalar(x`n') > 0 { display 10 }\nif 1 {\ndisplay 2\n} display 3\ncount";
    let parsed = parse_module(source).unwrap();
    let [
        _,
        Stmt::Command(loop_),
        Stmt::Command(branch),
        Stmt::Block(block),
        next,
    ] = parsed.suite().as_slice()
    else {
        panic!()
    };
    assert_eq!(loop_.opaque, [loop_.range]);
    assert_eq!(branch.opaque, [branch.range]);
    assert_eq!(&source[block.end.unwrap()], "} display 3");
    assert_eq!(&source[next.range()], "count");
    for invalid in [
        "while i < 3 { display 3 }",
        "if scalar(x`n') > 0 { display 3 }",
        "version 7\nif scalar(x`n' > 0 { display 3 }",
        "version 7\nif scalar(x`n') + { display 3 }",
        "version 7\nif 1 {\ncount\n} }",
        "version 8\nif 1 {\ncount\n} display 3",
        "version 7\nif 1 {\ncount",
    ] {
        assert!(parse_module(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn separate_brace_line_is_independent_of_else() {
    let source = "if 1 {\"\ndisplay 1\nelse\n}\nelse\n{\ndisplay 2\n}\n";
    let parsed = parse_module(source).unwrap();
    let [
        Stmt::Block(first),
        Stmt::Command(other),
        Stmt::Block(second),
    ] = parsed.suite().as_slice()
    else {
        panic!()
    };
    assert_eq!(&source[first.header], "if 1 {\"");
    assert_eq!(&source[other.name], "else");
    assert_eq!(&source[second.header], "{");
    assert_eq!(&source[second.body[0].range()], "display 2");
    for invalid in [
        "if 1\n{\ncount\n}",
        "else\ncount\n}",
        "version 7\nif 1 {\"\ncount\n}",
        "if 1 {\"oops\ncount\n}",
        "if 1 {\"\ncount",
    ] {
        assert!(parse_module(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn closing_brace_requires_a_boundary_since_version_8() {
    for source in [
        "if 1 { display 2 }",
        "if 0 {exit}",
        "if 1 {}",
        "version 8: if 1 { display 2 }",
        "program define demo\nversion 17\nif 1 {exit}\nend",
        "version 7\nversion 18\nif 1 { exit }",
        "if 1 {\ndisplay 2 }",
        "program define demo\nversion 7\nif 1 {exit}\nend\nif 1 {exit}",
    ] {
        let error = parse_module(source).unwrap_err();
        assert_eq!(error.error, ParseErrorType::InlineClosingBrace, "{source}");
        assert_eq!(&source[error.range()], "}");
    }
    for source in [
        "if 1 { display 2\n}",
        "if 1 {display \"}\"\n}",
        "version 7.0: if 1 { display 2 }",
        "version 7\nif 1 {\ndisplay 2 }",
        "program define demo\nversion 7\nif 1 {exit}\nend",
        "#d ;\nif 1 {; display 2; };\n#d cr",
        "if 1 {\nlocal raw {cmd:sum}\n}",
        "if 1 {\nlocal r }\n}",
        "program define helper\nif 1 {exit}\nend",
    ] {
        parse_module(source).unwrap();
    }
    assert_eq!(
        parse_module("if 1 { display 2").unwrap_err().error,
        ParseErrorType::ExpectedClosingBrace
    );
}

#[test]
fn line_literals_require_a_complete_display_item_or_label_target() {
    for source in [
        "display in gr as smcl _n \"sample `count`j''",
        "display as text _column(`x') \"abc\" ///\n    \"last item",
        "display in green \"n=\" in ye `v'[`i'] in gr \" units",
        "display as error /*\n*/ \"notice\"\"",
        "display as result %9.0g `x' \"",
        "display as text `\"including \"quotes\" at the end\"",
        "lab var x`i'_j \"label `i'",
        "label variable `name' \"hello",
        "local line`i' `\"display `\"new text `name'\"'",
    ] {
        let input = format!("{source}\r\ncount\n");
        let parsed = parse_module(&input).unwrap();
        let [first, next] = parsed.suite().as_slice() else {
            panic!("{source}")
        };
        assert_eq!(&input[first.range()], source);
        assert_eq!(&input[next.range()], "count");
    }

    for source in [
        "display as text _col(1) + \"x",
        "display as text \"a\" stray\"",
        "display `style' \"x",
        "display as error \"bad `outer`inner'",
        "display as text _col(2 \"x",
        "display = `\"x\"",
        "label define flag 1 \"x",
        "label variable x y \"x",
        "label variable x \"bad `name",
        "local line `\"display `\"no closing pair\"",
        "local line = `\"display `\"new text\"'",
        "#delimit ;\ndisplay as smcl as text \"text;",
    ] {
        let error = parse_module(source).unwrap_err();
        assert_eq!(error.error, ParseErrorType::UnterminatedString, "{source}");
    }
}

#[test]
fn ordinary_quotes_can_end_with_display_text_or_a_raw_macro_tail() {
    for source in [
        "di \"text",
        "display as error \"cannot write!",
        "noi di in red \"missing {opt clear}",
        "loc title : dis \"`title'",
        "local x e(name)\"",
        "return local groups \"\"`accum'\"",
    ] {
        let source = format!("{source}\r\ncount\n");
        let parsed = parse_module(&source).unwrap();
        let [first, next] = parsed.suite().as_slice() else {
            panic!()
        };
        assert_eq!(&source[first.range()], source.lines().next().unwrap());
        assert_eq!(&source[next.range()], "count");
    }

    // The title might not supply the missing opening quote and an empty
    // level would leave just a lone quote as the macro value.
    for source in [
        "if `title'\"==\"\" local title \"Table\"",
        "loc accum `level'\"",
        "return local groups \"",
        "local x \"unclosed",
        "local x = \"unclosed",
        "local x : display = \"unclosed",
        "di = \"unclosed",
        "di `\"unclosed",
        "di \"unclosed `name",
        "di \"unclosed ${name",
        "#delimit ;\ndi \"unclosed;",
    ] {
        let error = parse_module(source).unwrap_err();
        assert_eq!(error.error, ParseErrorType::UnterminatedString, "{source}");
    }
    let source = "local x = \"bad\ndi \"ok\nlocal y = \"bad\n";
    let parsed = parse_unchecked(source, ParseOptions::default());
    assert_eq!(parsed.errors().len(), 2);
    for error in parsed.errors() {
        assert_eq!(&source[error.range()], "\"bad");
    }
}

#[test]
fn capture_does_not_close_a_macro_reference() {
    // Stata 18 and 19 report r(198) even when the named string variable exists.
    let valid = "cap confirm string variable `temp', exact";
    let source = format!("cap confirm string variable `temp, exact\r\n{valid}\r\n");
    let parsed = parse_unchecked(&source, ParseOptions::default());
    let [error] = parsed.errors() else { panic!() };
    assert_eq!(error.error, ParseErrorType::UnterminatedMacro);
    assert_eq!(&source[error.range()], "`temp, exact");
    let stuff_stata_ast::Mod::Module(module) = parsed.syntax();
    assert_eq!(&source[module.body[1].range()], valid);
}

#[test]
fn evaluated_and_extended_macros_preserve_continuation_bytes() {
    let condition = "`=inlist(\"`kind'\", /// author's note\r\n    \"fruit\", \"nut\")'";
    let value = "`: ///\n    display `index' + 1'";
    let source = format!("if {condition} {{\nlocal result {value}\n}}\ncount\n");
    let parsed = parse_module(&source).unwrap();
    let [Stmt::Block(block), next] = parsed.suite().as_slice() else {
        panic!()
    };
    assert_eq!(block.body.len(), 1);
    assert_eq!(&source[next.range()], "count");
    let references: Vec<_> = parsed
        .tokens()
        .iter()
        .filter(|t| t.kind() == TokenKind::LocalMacro)
        .map(|t| &source[t.range()])
        .collect();
    assert_eq!(references, [condition, value]);
    for source in [
        "display `=3 +///\n 4'",
        "display `=3 + ///\n 4",
        "display `=3 + // comment\n 4'",
        "display `=length(\"bad ///\n text\")'",
        "local x `unfinished///\n next'",
        "display ${a///\n}",
        "display ${a // }\n}",
        "#delimit ;\ndisplay `a;\ndisplay b';",
        "#delimit ;\ndisplay ${a;\ndisplay b};",
    ] {
        assert_eq!(
            parse_module(source).unwrap_err().error,
            ParseErrorType::UnterminatedMacro,
            "{source}"
        );
    }
}

#[test]
fn macro_references_span_comments_and_non_logical_newlines() {
    for (directive, reference, kind) in [
        ("", "`unfinished ///\n next'", TokenKind::LocalMacro),
        (
            "",
            "`=1 /* it's \"x /* nested */\n */ + 2'",
            TokenKind::LocalMacro,
        ),
        ("", "`=length(\"/*\")'", TokenKind::LocalMacro),
        (
            "",
            r#"`=strlen(`"a " /* not a comment"')'"#,
            TokenKind::LocalMacro,
        ),
        (
            "",
            r#"`=strlen(`"a " // not a comment"')'"#,
            TokenKind::LocalMacro,
        ),
        (
            "",
            r#"`=strlen(`"a " /// not a continuation"')'"#,
            TokenKind::LocalMacro,
        ),
        (
            "",
            r#"`=strlen(`"a `"b " /* c"' // d"')'"#,
            TokenKind::LocalMacro,
        ),
        (
            "",
            r#"`: display strlen(`"a `"b " /* c"' // d"')'"#,
            TokenKind::LocalMacro,
        ),
        (
            "",
            r#"`=strlen("a" /* user's comment */)'"#,
            TokenKind::LocalMacro,
        ),
        ("", "${a/*}\n*/bc}", TokenKind::GlobalMacro),
        ("", "${a /// }\r\n}", TokenKind::GlobalMacro),
        ("#delimit ;\n", "`a\n'", TokenKind::LocalMacro),
        ("#delimit ;\n", "`=1 // '\r\n+ 2'", TokenKind::LocalMacro),
        (
            "#delimit ;\n",
            r#"`=strlen(`"a " ; // b"')'"#,
            TokenKind::LocalMacro,
        ),
        ("#delimit ;\n", "${a\n// }\n}", TokenKind::GlobalMacro),
        ("", "\"`a/*b'\"", TokenKind::String),
        ("", r#""a`b" /* don't */ "it's""#, TokenKind::String),
        ("", "\"a`b\" /// don't\r\n    \"it's\"", TokenKind::String),
        ("", r#"`"a`b" /* don't */ "'"#, TokenKind::String),
        (
            "#delimit ;\n",
            "\"a`b\" // don't\n\"it's\"",
            TokenKind::String,
        ),
        (
            "#delimit ;\n",
            "\"`=length(\n\"foo\")'\"",
            TokenKind::String,
        ),
    ] {
        let end = if directive.is_empty() { "" } else { ";" };
        let source = format!("{directive}display {reference}{end}\ncount{end}\n");
        let parsed = parse_module(&source).unwrap();
        let token = parsed.tokens().iter().find(|t| t.kind() == kind).unwrap();
        assert_eq!(&source[token.range()], reference);
        assert_eq!(&source[parsed.suite().last().unwrap().range()], "count");
    }

    for source in ["display `a/*'", "display ${a/*}"] {
        let parsed = parse_unchecked(source, ParseOptions::default());
        assert!(
            parsed
                .errors()
                .iter()
                .any(|error| error.error == ParseErrorType::UnterminatedComment)
        );
    }
    assert_eq!(
        parse_module("display \"`a ///\n'\"").unwrap_err().error,
        ParseErrorType::UnterminatedString
    );
}

#[test]
fn apostrophes_in_comments_do_not_close_quoted_macros() {
    let source = r#"local x "foo`bar" // user's input
display "`x'"
display "a`b" /* don't fail */
display "a`b" /// don't
    "more"
display "a`b`c" /* don't */
"#;
    let parsed = parse_module(source).unwrap();
    let tokens: Vec<_> = parsed
        .tokens()
        .iter()
        .filter(|t| t.kind() == TokenKind::String || t.kind().is_comment())
        .map(|t| (t.kind(), &source[t.range()]))
        .collect();
    assert_eq!(
        tokens,
        [
            (TokenKind::String, r#""foo`bar""#),
            (TokenKind::Comment, "// user's input"),
            (TokenKind::String, r#""`x'""#),
            (TokenKind::String, r#""a`b""#),
            (TokenKind::BlockComment, "/* don't fail */"),
            (TokenKind::String, r#""a`b""#),
            (TokenKind::Continuation, "/// don't"),
            (TokenKind::String, r#""more""#),
            (TokenKind::String, r#""a`b`c""#),
            (TokenKind::BlockComment, "/* don't */"),
        ]
    );

    let parsed = parse_unchecked("display \"a`b\" /* don't", ParseOptions::default());
    let [error] = parsed.errors() else { panic!() };
    assert_eq!(error.error, ParseErrorType::UnterminatedComment);
}

#[test]
fn backtick_as_a_literal_or_token_separator() {
    let source = "local t = \"`\" + `\"\"\"'\nlocal x : subinstr local t \"`\" \"'\", all\ngettoken head tail : t, parse(`) // split\nif strpos(\"`t'\", \"`\") count\n";
    let parsed = parse_module(source).unwrap();
    assert_eq!(parsed.suite().len(), 4);
    let ticks: Vec<_> = parsed
        .tokens()
        .iter()
        .filter(|t| matches!(&source[t.range()], "\"`\"" | "`"))
        .map(Token::kind)
        .collect();
    assert_eq!(
        ticks,
        [
            TokenKind::String,
            TokenKind::String,
            TokenKind::Other,
            TokenKind::String
        ]
    );
    for source in [
        "gettoken a b : t, parse(`x)",
        "gettoken a b : t, parse(,) other(`)",
        "gettoken a b : t, other(p(`))",
        "gettoken a b : t p(`)",
        "display gettoken, parse(`)",
        "display f(`)",
        "local x `",
    ] {
        assert_eq!(
            parse_module(source).unwrap_err().error,
            ParseErrorType::UnterminatedMacro,
            "{source}"
        );
    }
}

#[test]
fn gettoken_parse_characters() {
    for source in [
        "gettoken h r : t, p(`)",
        "gettoken h r : t, pa(`)",
        "gettoken h r : t, quotes parse(`)",
        "quietly gettoken h r : t, parse(`)",
        "capture gettoken h r : t, parse(,`)",
        "gettoken h r : t, parse(`,)",
        "gettoken h r : t, parse(` )",
        "if 1 gettoken h r : t, parse(`)",
        "if inlist(x, 1, 2) qui gettoken h r : t, p(,` )",
    ] {
        let parsed = parse_module(source).unwrap();
        assert!(
            parsed
                .tokens()
                .iter()
                .any(|token| token.kind() == TokenKind::Other && &source[token.range()] == "`"),
            "{source}"
        );
    }
    let source = "gettoken h r : t, p(,`mac'`*')";
    let parsed = parse_module(source).unwrap();
    let macros: Vec<_> = parsed
        .tokens()
        .iter()
        .filter(|t| t.kind() == TokenKind::LocalMacro)
        .map(|t| &source[t.range()])
        .collect();
    assert_eq!(macros, ["`mac'", "`*'"]);
}

#[test]
fn plain_strings_end_after_literal_backticks() {
    let source = r#"local a = "hello`"
local b = "hello\`"
display "a`" "b"
display ("`"=="`")
if "x`" == "x`" {
    display ("hello`" + "world'")
}
local c = "foo `= `"bar"'' baz"
display `"a `"b"' c"'
display "`"nested"'"
"#;
    let parsed = parse_module(source).unwrap();
    let strings: Vec<_> = parsed
        .tokens()
        .iter()
        .filter(|t| t.kind() == TokenKind::String)
        .map(|t| &source[t.range()])
        .collect();
    assert_eq!(
        strings,
        [
            r#""hello`""#,
            r#""hello\`""#,
            r#""a`""#,
            r#""b""#,
            r#""`""#,
            r#""`""#,
            r#""x`""#,
            r#""x`""#,
            r#""hello`""#,
            r#""world'""#,
            r#""foo `= `"bar"'' baz""#,
            r#"`"a `"b"' c"'"#,
            r#""`""#,
            r#""'""#,
        ]
    );
}

#[test]
fn literal_closers_in_word_lists_and_raw_locals() {
    let rows = "matrix rownames `target' = `names'\"";
    let parsed = parse_module(rows).unwrap();
    let [Stmt::Command(command)] = parsed.suite().as_slice() else {
        panic!()
    };
    assert_eq!(
        &rows[command.arguments.unwrap()],
        "rownames `target' = `names'\""
    );
    for source in [
        "local n : word count `items'\"",
        "local end : word `i' of `items'\"",
        "global PICK : word 3 of `items'\"",
        "local text `\"`partial'\"'\"'",
        "local notes `notes' \"`\"gap\"'\" `tail'",
    ] {
        let parsed = parse_module(source).unwrap();
        let [Stmt::Macro(definition)] = parsed.suite().as_slice() else {
            panic!("{source}")
        };
        assert_eq!(&source[definition.range], source);
        assert_eq!(definition.value.unwrap().end(), definition.end());
    }
    for source in [
        "matrix rownames target = `names' \"",
        "matrix target = `names'\"",
        "local n : word count `items' \"",
        "local n : word of `items'\"",
        "local n : word count `items'\"oops",
        "local text = `\"`partial'\"'\"'",
        "local text `\"`partial\"'",
    ] {
        assert_eq!(
            parse_module(source).unwrap_err().error,
            ParseErrorType::UnterminatedString,
            "{source}"
        );
    }
}

#[test]
fn nested_macro_openers_ignore_backslashes() {
    for reference in [
        r#"`= "\`x'"'"#,
        r#"`= "\\`x'"'"#,
        r#"`= "\\\`x'"'"#,
        r#"`: display "\`x'"'"#,
        r#"`= "a\`b" + "c'"'"#,
    ] {
        let quoted = format!("`\"{reference}\"'");
        let source = format!("local s {reference}\ndisplay {quoted}\n");
        let parsed = parse_module(&source).unwrap();
        let tokens: Vec<_> = parsed
            .tokens()
            .iter()
            .filter(|t| matches!(t.kind(), TokenKind::LocalMacro | TokenKind::String))
            .map(|t| (t.kind(), &source[t.range()]))
            .collect();
        assert_eq!(
            tokens,
            [
                (TokenKind::LocalMacro, reference),
                (TokenKind::String, quoted.as_str()),
            ]
        );
    }
    assert_eq!(
        parse_module(r#"local q1 `= "a\`" + "b"'"#)
            .unwrap_err()
            .error,
        ParseErrorType::UnterminatedMacro
    );
}

#[test]
fn only_one_backslash_escapes_a_top_level_macro() {
    let source = r#"local a \`x'
local b \\`y'
local c \\\`z'
display ("a \`b" + "c'")
display ("a \\`b" + "c'")
display ("a \\\`b" + "c'")
display `"foo \`"hello"' world"'
"#;
    let parsed = parse_module(source).unwrap();
    let references: Vec<_> = parsed
        .tokens()
        .iter()
        .filter(|t| matches!(t.kind(), TokenKind::LocalMacro | TokenKind::String))
        .map(|t| &source[t.range()])
        .collect();
    assert_eq!(
        references,
        [
            "`y'",
            "`z'",
            r#""a \`b""#,
            r#""c'""#,
            r#""a \\`b" + "c'""#,
            r#""a \\\`b" + "c'""#,
            r#"`"foo \`"hello"' world"'"#,
        ]
    );
}

#[test]
fn unmatched_ticks_do_not_hide_nested_macros_or_string_ends() {
    let source = "#delimit ;\ndisplay \"a`b\";\ndisplay \"it's\";";
    let parsed = parse_module(source).unwrap();
    assert_eq!(parsed.suite().len(), 3);

    let source = format!(
        "display \"{} `=word(\"a b\",1)'\"\r\ndisplay \"a`b\"\n",
        "`α".repeat(8192)
    );
    let parsed = parse_module(&source).unwrap();
    let strings: Vec<_> = parsed
        .tokens()
        .iter()
        .filter(|t| t.kind() == TokenKind::String)
        .map(|t| &source[t.range()])
        .collect();
    assert_eq!(strings.len(), 2);
    assert!(strings[0].ends_with("`=word(\"a b\",1)'\""));
    assert_eq!(strings[1], "\"a`b\"");
    assert_eq!(
        parse_module("display \"`a`b`c\r").unwrap_err().error,
        ParseErrorType::UnterminatedString
    );
}
