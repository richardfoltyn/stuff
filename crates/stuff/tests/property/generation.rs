//! Small composable strategies. Shrink the grammar choices, child expressions,
//! statement lists and layout independently before printing the failing source.
use proptest::prelude::*;

pub(super) fn choice(values: &'static [&'static str]) -> impl Strategy<Value = &'static str> {
    prop::sample::select(values)
}

pub(super) fn newline() -> impl Strategy<Value = &'static str> {
    choice(&["\n", "\r\n", "\r"])
}

fn reference() -> impl Strategy<Value = String> {
    let name = choice(&["x", "λ", "id_2", "i", "flag"]);
    (name, 0..7).prop_map(|(name, kind)| match kind {
        0 => format!("`{name}'"),
        1 => format!("${name}"),
        2 => format!("${{{name}}}"),
        3 => format!("``{name}''"),
        4 => format!("`left`{name}''"),
        5 => format!("`=abs(`{name}')'"),
        _ => format!("`: word 1 of `{name}''"),
    })
}

pub(super) fn macros() -> impl Strategy<Value = String> {
    (
        reference(),
        reference(),
        choice(&["", " ", "_", "42"]),
        newline(),
        any::<bool>(),
    )
        .prop_map(|(a, b, join, nl, compound)| {
            let text = if compound {
                format!("`\"α `\"{a}{join}{b}\"'  ; //\"'")
            } else {
                format!("\"π{a}{join}{b} ; //\"")
            };
            format!("local v`i' {a}{join}{b}_tail{nl}global X {text}{nl}di {text}")
        })
}

fn expression() -> impl Strategy<Value = String> {
    let atom = prop_oneof![
        reference(),
        (0..100u16).prop_map(|i| i.to_string()),
        choice(&["x", "α", "x[_n-1]", "A[1,2]", "1.25", "\"é\""]).prop_map(str::to_owned),
    ];
    atom.prop_recursive(4, 24, 2, |inner| {
        prop_oneof![
            (
                inner.clone(),
                choice(&["+", "-", " * ", "/", "^", "==", " & "]),
                inner.clone()
            )
                .prop_map(|(lhs, op, rhs)| format!("({lhs}{op}{rhs})")),
            inner.clone().prop_map(|x| format!("abs( {x} )")),
            inner.prop_map(|x| format!("-({x})")),
        ]
    })
}

fn statement() -> impl Strategy<Value = String> {
    prop_oneof![
        expression().prop_map(|e| format!("gen v={e}")),
        (
            choice(&["", "qui ", "cap noi ", "by id: ", "version 18: "]),
            choice(&["aw", "pw", "fw", "iw"]),
            1..13usize
        )
            .prop_map(|(prefix, weight, n)| format!(
                "{prefix}sum {}z [{weight}=w+1], d",
                "income  ".repeat(n)
            )),
        choice(&[
            "* note\n/* outer /* nested */ */ count",
            "gen x=1 /// note\n +2 // tail",
            "gen x=1 ///\n +3",
            "local n=`=max(1, /// note\n 2)'",
            "di `: word 1 of /// note\n alpha beta'",
            "di as text \"α",
            "label variable x \"β",
            "local suffix _`which'",
            "di `cmd'`i'${X}$Y",
            "if (0`flag') loc k = 1",
            "if (x > 0) qui reg y x, rob",
            "`prefix' sum x",
            "mycmd raw  `x'  /*keep*/  a",
            "input str5 x\n  α\n  *data\nend",
            "mata:\n  x = \"end\"\nend",
            "python:\ns = \"\"\"\nend\n\"\"\"\nend",
            "if 1 mata:  x=  2",
            "python: print('`x') #  keep",
            "qui _byobs {\n  update y = x + ///\n  2\n  score z = b, missval(0)\n} in 1/2 if x",
            "novarabbrev {\ncapture break noisily {\nsum x\n}\n}",
            "program define demo\nversion 3.1\nif _b[%`_%_i] == 2 {\ndi %_i\n}\nend",
            "program p\nversion 7\nwhile i<3 { local i=`i'+1 }\nend",
            "program handle, plugin using(\"x\")",
            "#d ;\n* a; gen x=1\n+2; sum y, d; // noqa: ABR001\n#delimit cr;",
            "#delimit ;\nif 1 {; gen x=3; }; \n#d cr",
        ])
        .prop_map(str::to_owned),
    ]
}

pub(super) fn module() -> impl Strategy<Value = String> {
    let body = statement().prop_recursive(3, 10, 2, |inner| {
        (
            choice(&[
                "if x>1",
                "while x",
                "foreach item in $ITEMS",
                "forv i=1/$LIMIT",
                "qui",
            ]),
            prop::collection::vec(inner, 1..=2),
        )
            .prop_map(|(header, lines)| format!("{header} {{\n{}\n}}", lines.join("\n")))
    });
    let line = (body, newline(), choice(&["", "   ", "\t"]))
        .prop_map(|(body, nl, indent)| format!("{indent}{}{nl}", body.replace('\n', nl)));
    (
        any::<bool>(),
        prop::collection::vec(line, 1..=4),
        choice(&[
            "",
            "count",
            "  ",
            "/* unfinished",
            "input x\n 1",
            "gen y=1\n",
            "program p\nend\nexit\n  } `bad\n\n",
            "program p\nend\nmata:\nx=1\nend\nexit\n  di \"unfinished",
        ]),
    )
        .prop_map(|(bom, lines, tail)| {
            let start = if bom { "\u{feff}" } else { "" };
            format!("{start}{}{tail}", lines.concat())
        })
}

pub(super) fn malformed() -> impl Strategy<Value = String> {
    (
        choice(&[
            "di=\"missing",
            "local x = `bad",
            "gen x=",
            "reg x [pw=]",
            "}",
            "if (0`flag') local x =",
            "version :",
            "gen x = (1]",
            "if 1 { exit }",
            "_byobs {\nupdate x =\n}",
            "#d ;\ngen x=; #d cr",
        ]),
        newline(),
        any::<bool>(),
    )
        .prop_map(|(error, nl, terminated)| {
            let end = if terminated { nl } else { "" };
            format!(
                "* edit{nl}sum x, d{nl}{}{nl}count{end}",
                error.replace('\n', nl)
            )
        })
}

pub(super) fn fragments() -> impl Strategy<Value = String> {
    let part = prop_oneof![
        6 => choice(&["`", "'", "\"", "`\"", "\"'", "$", "${", " ", "}", "[", "]", "(", ")", "=", ";", "/*", "*/", "///", "//", "*", "\n", "\r", "\r\n", "\u{feff}", "π", "🦀"]).prop_map(str::to_owned),
        2 => choice(&["if ", "gen x=", "su", "#d ;\n", "program p\n", "loc ", "\nend", "mata:", "input x\n", " // fmt: off", " // noqa"]).prop_map(str::to_owned),
        1 => any::<char>().prop_map(|c| c.to_string()),
    ];
    prop_oneof![
        prop::collection::vec(part, 0..48).prop_map(|parts| parts.concat()),
        (module(), 0..100usize).prop_map(|(mut text, pct)| {
            text.truncate(text.floor_char_boundary(text.len() * pct / 100));
            text
        }),
    ]
}
