use super::*;

struct Corpus<'a> {
    source: &'a str,
    parsed: Parsed<ModModule>,
    index: Indexer,
    lines: LineIndex,
}
impl<'a> Corpus<'a> {
    fn new(source: &'a str) -> Self {
        let parsed = parse_module(source).unwrap();
        let index = Indexer::from_tokens(parsed.tokens(), source);
        let lines = LineIndex::from_source_text(source);
        Self {
            source,
            parsed,
            index,
            lines,
        }
    }
    fn line(&self, offset: TextSize) -> usize {
        self.lines.line_index(offset).to_zero_indexed() + 1
    }
    fn line_start(&self, line: usize) -> TextSize {
        self.lines
            .line_start(OneIndexed::new(line).unwrap(), self.source)
    }
    fn statement(&self, start: usize, end: usize) -> &'a str {
        let range = self
            .index
            .statement_ranges()
            .iter()
            .find(|r| self.line(r.start()) == start)
            .unwrap();
        assert_eq!(self.line(range.end()), end);
        &self.source[*range]
    }
    fn tokens_on(&self, line: usize) -> &[stuff_stata_ast::token::Token] {
        self.parsed.tokens().in_range(TextRange::new(
            self.line_start(line),
            self.line_start(line + 1),
        ))
    }
    fn snapshot(&self) -> String {
        let nodes = validate(self.source, &self.parsed);
        let mut snapshot = String::new();
        writeln!(
            snapshot,
            "{} bytes, {} statements, {} comments, {} continuations, {} opaque ranges",
            self.source.len(),
            self.index.statement_ranges().len(),
            self.index.comment_ranges().len(),
            self.index.continuation_ranges().len(),
            nodes.opaque.len()
        )
        .unwrap();
        for stmt in &nodes.statements {
            if let Stmt::Protected(node) = stmt {
                writeln!(
                    snapshot,
                    "{:?} {:?}..{:?} {}",
                    node.kind,
                    node.range.start(),
                    node.range.end(),
                    if node.end.is_some() {
                        "block"
                    } else {
                        "inline"
                    }
                )
                .unwrap();
            }
        }
        for range in nodes.opaque {
            let text = &self.source[range];
            let head = text.split_whitespace().next().unwrap();
            writeln!(snapshot, "{:?}..{:?} {}", range.start(), range.end(), head).unwrap();
        }
        snapshot
    }
    fn delimiters(&self) -> Vec<(usize, Delimiter)> {
        validate(self.source, &self.parsed)
            .statements
            .iter()
            .filter_map(|s| {
                if let Stmt::Directive(d) = s {
                    Some((self.line(d.start()), d.delimiter))
                } else {
                    None
                }
            })
            .collect()
    }
    fn blocks(&self, kind: ProtectedKind) -> Vec<usize> {
        validate(self.source, &self.parsed)
            .statements
            .iter()
            .filter_map(|s| {
                if let Stmt::Protected(p) = s
                    && p.kind == kind
                    && p.end.is_some()
                {
                    Some(self.line(p.start()))
                } else {
                    None
                }
            })
            .collect()
    }
}

macro_rules! corpus {
    ($name:literal) => {{
        let corpus = Corpus::new(include_str!(concat!(
            "../../../../tests/fixtures/ssc/",
            $name
        )));
        assert_eq!(
            corpus.snapshot(),
            include_str!(concat!("../snapshots/", $name, ".snap"))
        );
        corpus
    }};
}

#[test]
fn apc() {
    let example = corpus!("apc/apc_example.do");
    assert_eq!(
        example.delimiters(),
        [
            (22, Delimiter::Semicolon),
            (44, Delimiter::Cr),
            (48, Delimiter::Semicolon),
            (70, Delimiter::Cr)
        ]
    );
    let ado = corpus!("apc/apc_ie.ado");
    assert!(ado.statement(9, 15).starts_with("syntax varlist"));
    let nodes = validate(ado.source, &ado.parsed);
    let syntax = nodes
        .statements
        .iter()
        .find_map(|s| {
            if let Stmt::Command(c) = s
                && &ado.source[c.name] == "syntax"
            {
                Some(c)
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(
        syntax.weights[0]
            .names
            .iter()
            .map(|r| &ado.source[*r])
            .collect::<Vec<_>>(),
        ["fw", "aw", "pw", "iw"]
    );
    assert!(syntax.weights[0].declaration);
}

#[test]
fn ipfraking() {
    let example = corpus!("ipfraking/ipfraking-examples.do");
    assert!(example.statement(87, 89).ends_with("trimloabs( 2000 )"));
    let data = corpus!("ipfraking/wgtcollapse-example.do");
    assert!(data.statement(44, 46).ends_with("meta"));
    assert_eq!(data.blocks(ProtectedKind::Input), [113]);
    assert_eq!(
        data.index.protected_ranges()[0],
        TextRange::new(data.line_start(114), data.line_start(135))
    );
    assert_eq!(data.statement(135, 135), "end");
    assert_eq!(data.statement(137, 137), "set seed 135042");
}

#[test]
fn fredweb() {
    let corpus = corpus!("freduse/_fredweb.ado");
    let tokens = corpus.tokens_on(38);
    assert!(tokens.iter().any(|t| t.kind() == TokenKind::String
        && &corpus.source[t.range()] == "\"https://fred.stlouisfed.org/data\""));
    assert!(!tokens.iter().any(|t| t.kind().is_comment()));
    let nodes = validate(corpus.source, &corpus.parsed);
    let calls = nodes
        .statements
        .iter()
        .filter_map(|s| {
            if let Stmt::Protected(p) = s
                && p.kind == ProtectedKind::Mata
                && p.end.is_none()
            {
                Some(corpus.line(p.start()))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(calls, [14, 56]);
    assert_eq!(corpus.blocks(ProtectedKind::Mata), [] as [usize; 0]);
}

#[test]
fn estout() {
    let tab = corpus!("estout/esttab.ado");
    for (line, needle) in [(382, "`no`opt''"), (473, "``mode'_modelwidth'")] {
        let tokens = tab.tokens_on(line);
        assert!(
            tokens
                .iter()
                .any(|t| t.kind() == TokenKind::LocalMacro && &tab.source[t.range()] == needle)
        );
        assert_eq!(&tab.source[tokens.last().unwrap().range()], "\r\n");
    }
    assert!(
        tab.tokens_on(382)
            .iter()
            .any(|t| t.kind() == TokenKind::String && &tab.source[t.range()] == "\"``opt''\"")
    );
    assert!(
        tab.tokens_on(472)
            .iter()
            .any(|t| t.kind() == TokenKind::String
                && &tab.source[t.range()] == "\"``mode'_modelwidth'\"")
    );
    assert_eq!(
        &tab.source[tab.tokens_on(472).last().unwrap().range()],
        "\r\n"
    );
    let out = corpus!("estout/estout.ado");
    assert_eq!(out.blocks(ProtectedKind::Mata), [4876, 4966]);
}

#[test]
fn mata() {
    let oaxaca = corpus!("oaxaca/oaxaca.ado");
    assert_eq!(oaxaca.blocks(ProtectedKind::Mata), [1229]);
    let byperron = corpus!("byperron/byperron.ado");
    assert_eq!(byperron.blocks(ProtectedKind::Mata), [385]);
}

#[test]
fn reghdfe() {
    let corpus = corpus!("reghdfe/reghdfe.ado");
    assert_eq!(
        corpus.delimiters(),
        [(120, Delimiter::Semicolon), (190, Delimiter::Cr)]
    );
    let comments = corpus
        .index
        .comment_ranges()
        .comments_in_range(TextRange::new(
            corpus.line_start(120),
            corpus.line_start(190),
        ));
    assert!(
        comments
            .iter()
            .any(|r| corpus.source[*r].contains("EG: miniter(#)"))
    );
    assert!(corpus.tokens_on(393).iter().any(
        |t| t.kind() == TokenKind::String && corpus.source[t.range()].contains("`\"``opt''\"'")
    ));
}

#[path = "../../../../tests/fixtures/ssc.rs"]
mod fixtures;

#[test]
fn full_corpus() {
    fixtures::for_each(|name, source, row| {
        let parsed = parse_unchecked(source, ParseOptions::default());
        reconstruct(source, &parsed);
        let stuff_stata_ast::Mod::Module(module) = parsed.syntax();
        let nodes = validate_module(source, module);
        for (field, count) in [
            ("statements", nodes.statements.len()),
            ("opaque", nodes.opaque.len()),
            ("errors", parsed.errors().len()),
        ] {
            let expected = row.get(field).map_or(0, |v| v.as_integer().unwrap());
            assert_eq!(i64::try_from(count).unwrap(), expected, "{name} {field}");
        }
        for error in parsed.errors() {
            assert!(
                source
                    .get(error.start().to_usize()..error.end().to_usize())
                    .is_some(),
                "{name} {error}"
            );
        }
    });
}
