use super::{CliTest, corpus};
use ruff_text_size::{Ranged, TextRange};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    collections::BTreeMap,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};
use stuff_stata_ast::{
    Expr, Mod, OptionArgument, Prefix, Stmt, Weight,
    token::TokenKind,
    visitor::{self, Visitor},
};
use stuff_stata_parser::{ParseError, ParseOptions, parse_module, parse_unchecked};

#[derive(Default)]
struct Spans {
    fixing: bool,
    protected: Vec<TextRange>,
    statements: usize,
    opaque: usize,
    names: std::collections::HashSet<TextRange>,
}

impl<'a> Visitor<'a> for Spans {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        self.statements += 1;
        match stmt {
            Stmt::Command(command) => {
                self.opaque += command.opaque.len();
                self.protected.extend(&command.opaque);
                self.names.insert(command.name);
                self.names.extend(command.subcommand);
            }
            Stmt::Program(program) => {
                self.names.insert(program.keyword);
                self.names.extend(program.define);
            }
            Stmt::Macro(definition) => {
                self.names.insert(definition.keyword);
            }
            Stmt::Block(block) => {
                self.names.insert(block.keyword);
            }
            Stmt::Protected(node) => self.protected.push(if self.fixing {
                node.unprefixed_range()
            } else {
                node.range
            }),
            _ => {}
        }
        visitor::walk_stmt(self, stmt);
    }
    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Opaque(node) = expr {
            self.opaque += 1;
            self.protected.push(node.range);
        }
        visitor::walk_expr(self, expr);
    }
    fn visit_prefix(&mut self, prefix: &'a Prefix) {
        self.names.insert(prefix.name);
    }
    fn visit_option(&mut self, option: &'a OptionArgument) {
        self.names.insert(option.name);
    }
    fn visit_weight(&mut self, weight: &'a Weight) {
        self.names.extend(&weight.names);
        if let Some(expr) = &weight.expression {
            self.visit_expr(expr);
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Structure<'a> {
    tokens: Vec<(TokenKind, Cow<'a, str>)>,
    protected: Vec<&'a str>,
    macro_edges: Vec<(bool, bool)>,
}

// Independently pin the permitted spelling changes in the corpus.
fn expanded(text: &str) -> &str {
    match text {
        "cou" => "count",
        "d" | "desc" => "describe",
        "l" | "li" => "list",
        "mat" => "matrix",
        "di" | "dis" | "disp" => "display",
        "loc" => "local",
        "capt" | "cap" => "capture",
        "forv" | "forval" => "forvalues",
        "pr" | "prog" => "program",
        "qui" => "quietly",
        "g" | "gen" => "generate",
        "eret" => "ereturn",
        "tab" => "tabulate",
        "n" | "no" | "noi" => "noisily",
        "su" | "sum" | "summ" => "summarize",
        "est" => "estimates",
        "sto" => "store",
        "la" | "lab" => "label",
        "ret" => "return",
        "var" => "variable",
        "def" => "define",
        "val" => "values",
        "ren" => "rename",
        "reg" => "regress",
        "sca" => "scalar",
        "mean" => "meanonly",
        "nocons" => "noconstant",
        "rob" => "robust",
        "sep" => "separator",
        _ => Weight::canonical_name(text).unwrap_or(text),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    Fix,
    Format,
}

fn structure(source: &str, pass: Pass) -> Structure<'_> {
    let parsed = parse_module(source).unwrap();
    let mut spans = Spans {
        fixing: pass == Pass::Fix,
        ..Spans::default()
    };
    spans.visit_body(parsed.suite());
    let mut tokens = Vec::new();
    let mut newline_mode = true;
    let mut statement = false;
    let mut macro_edges = Vec::new();
    for (i, token) in parsed.tokens().iter().enumerate() {
        let start = token.start().to_usize();
        if token.kind() == TokenKind::Whitespace
            && (start == 0 || source[..start].ends_with(['\r', '\n', '\u{feff}']))
        {
            continue;
        }
        let mut text = &source[token.range()];
        if pass == Pass::Format {
            match token.kind() {
                TokenKind::Whitespace | TokenKind::NonLogicalNewline => continue,
                TokenKind::Continuation if text.trim_end() == "///" => continue,
                TokenKind::Newline => {
                    if !statement {
                        continue;
                    }
                    statement = false;
                }
                TokenKind::Comment => text = text[2..].trim_matches([' ', '\t']),
                TokenKind::Semicolon => statement = false,
                kind if !kind.is_trivia() => statement = true,
                _ => {}
            }
            if token.kind().is_macro() {
                let adjacent = |pos: usize| {
                    parsed
                        .tokens()
                        .get(pos)
                        .is_some_and(|t| !t.kind().is_trivia() && !t.kind().is_boundary())
                };
                macro_edges.push((i > 0 && adjacent(i - 1), adjacent(i + 1)));
            }
            tokens.push((token.kind(), Cow::Borrowed(text)));
            continue;
        }
        if token.kind() == TokenKind::Directive {
            newline_mode = text.ends_with("cr");
        }
        if token.kind() == TokenKind::StarComment
            && newline_mode
            && !text.starts_with("*!")
            && !text.contains(['\n', '\r'])
        {
            let body = &text[1..];
            let space = if body.is_empty() || body.starts_with(char::is_whitespace) {
                ""
            } else {
                " "
            };
            tokens.push((TokenKind::Comment, Cow::Owned(format!("//{space}{body}"))));
            continue;
        }
        if spans.names.contains(&token.range()) {
            text = expanded(text);
        }
        tokens.push((token.kind(), Cow::Borrowed(text)));
    }
    // EOF itself terminates the last command, even without a newline.
    if pass == Pass::Format && matches!(tokens.last(), Some((TokenKind::Newline, _))) {
        tokens.pop();
    }
    Structure {
        tokens,
        macro_edges,
        protected: spans
            .protected
            .iter()
            .map(|&range| &source[range])
            .collect(),
    }
}

#[derive(Default)]
struct Record {
    statements: usize,
    opaque: usize,
    protected: usize,
    protected_bytes: usize,
    syntax_errors: usize,
    refusal: Option<ParseError>,
    rules: [usize; 4],
    safe: usize,
    format: &'static str,
    combined: &'static str,
    sha256: String,
}

impl Record {
    fn parse(source: &str) -> Self {
        let parsed = parse_unchecked(source, ParseOptions::default());
        let Mod::Module(module) = parsed.syntax();
        let mut spans = Spans::default();
        spans.visit_body(&module.body);
        Self {
            statements: spans.statements,
            opaque: spans.opaque,
            protected: spans.protected.len() - spans.opaque,
            protected_bytes: spans.protected.iter().map(|&r| source[r].len()).sum(),
            syntax_errors: parsed.errors().len(),
            refusal: parsed.errors().first().cloned(),
            ..Self::default()
        }
    }

    fn snapshot(&self, path: &Path) -> String {
        let name = path.to_str().unwrap().replace('\\', "/");
        let mut row = format!(
            "{name:?} = {{ statements = {}, opaque = {}, protected = {}, protected_bytes = {}, rules = {:?}, safe = {}",
            self.statements,
            self.opaque,
            self.protected,
            self.protected_bytes,
            self.rules,
            self.safe
        );
        if let Some(error) = &self.refusal {
            let reason = error.to_string();
            write!(
                row,
                ", errors = {}, format = \"refused\", reason = {reason:?}",
                self.syntax_errors
            )
            .unwrap();
        } else {
            write!(
                row,
                ", format = {:?}, combined = {:?}, sha256 = {:?}",
                self.format, self.combined, self.sha256
            )
            .unwrap();
        }
        row.push_str(" }");
        row
    }
}

type Records = BTreeMap<PathBuf, Record>;

fn run(test: &CliTest, command: &str, flags: &[&str], status: i32) -> std::process::Output {
    let mut args = vec![command, "--isolated", "-n"];
    args.extend(flags);
    test.run(&args, b"", status)
}

fn lint(test: &CliTest, records: &mut Records) {
    // Stream one report at a time instead of retaining the entire expanded JSON tree.
    let output = run(test, "check", &["--output-format", "json-lines"], 1);
    let mut invalid = BTreeMap::new();
    for line in std::str::from_utf8(&output.stdout).unwrap().lines() {
        let diagnostic: serde_json::Value = serde_json::from_str(line).unwrap();
        let path = Path::new(diagnostic["filename"].as_str().unwrap());
        // Inputs are split into two subdirectories to isolate expected CLI errors.
        let name = path
            .strip_prefix(&test.0)
            .unwrap()
            .components()
            .skip(1)
            .collect::<PathBuf>();
        let row = records.get_mut(&name).unwrap();
        let code = diagnostic["code"].as_str().unwrap();
        if code == "invalid-syntax" {
            *invalid.entry(name).or_insert(0) += 1;
            assert!(diagnostic["fix"].is_null());
        } else {
            let rule = ["ABR001", "ABR002", "ABR003", "C001"]
                .iter()
                .position(|&s| s == code)
                .expect("unexpected diagnostic");
            row.rules[rule] += 1;
            row.safe += usize::from(diagnostic["fix"]["applicability"] == "safe");
        }
    }
    for (name, row) in records {
        assert_eq!(
            invalid.get(name).copied().unwrap_or(0),
            row.syntax_errors,
            "{}",
            name.display()
        );
    }
    run(test, "check", &["--fix", "--exit-non-zero-on-fix", "-s"], 1);
}

fn check_refusal(test: &CliTest, name: &Path, reason: &ParseError, original: &[u8]) {
    let path = Path::new("refused").join(name);
    let file = path.to_str().unwrap();
    let bytes = || fs::read(test.0.join(&path)).unwrap();
    assert!(bytes() == original, "wrote refused {file} during lint");
    let output = run(
        test,
        "format",
        &["--check", "--output-format", "json", file],
        2,
    );
    let reports: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0]["code"], "invalid-syntax", "{file}");
    assert_eq!(reports[0]["message"], reason.error.to_string(), "{file}");
    assert!(reports[0]["fix"].is_null());
    run(test, "format", &[file], 2);
    assert!(bytes() == original, "wrote refused {file} during format");
}

fn format_files(test: &CliTest, records: &mut Records, combined: bool) {
    let dir = test.0.join("valid");
    let read = || {
        records
            .iter()
            .filter(|(_, row)| row.refusal.is_none())
            .map(|(name, _)| (name.clone(), fs::read_to_string(dir.join(name)).unwrap()))
            .collect::<BTreeMap<_, _>>()
    };
    let before = read();
    let flags = ["--exit-non-zero-on-format", "valid"];
    run(test, "format", &flags, 1);
    let formatted = read();
    for (name, source) in &before {
        let output = &formatted[name];
        let row = records.get_mut(name).unwrap();
        let status = if source == output {
            "unchanged"
        } else {
            "changed"
        };
        if combined {
            row.combined = status;
            row.sha256 = format!("{:x}", Sha256::digest(output.as_bytes()));
        } else {
            row.format = status;
        }
        if name.ends_with("apc_ie.ado") {
            assert_eq!(output.lines().nth(1), Some("*! v1.2 24July2006 SSW"));
        }
        assert!(
            structure(source, Pass::Format) == structure(output, Pass::Format),
            "unexpected formatting edit in {}",
            name.display()
        );
    }
    // Suppress summaries about remaining unsafe fixes without hiding any patch.
    let diff = |cmd| run(test, cmd, &["-q", "--diff", "valid"], 0).stdout;
    assert_eq!(diff("format"), b"");
    if combined {
        assert_eq!(diff("check"), b"");
        run(
            test,
            "check",
            &["--fix-only", "--exit-non-zero-on-fix", "valid"],
            0,
        );
    }
    run(test, "format", &flags, 0);
    for (name, output) in formatted {
        assert!(
            fs::read(dir.join(&name)).unwrap() == output.as_bytes(),
            "unstable writes in {}",
            name.display()
        );
    }
}

#[test]
fn combined_workflow() {
    let root = corpus::root();
    let fixed = CliTest::new();
    let pristine = CliTest::new();
    let mut records = Records::new();
    let sources = corpus::sources();
    for source in &sources {
        let name = &source.path;
        let text = fs::read_to_string(root.join(name)).unwrap();
        let row = Record::parse(&text);
        let scope = if row.refusal.is_some() {
            "refused"
        } else {
            pristine.write(Path::new("valid").join(name).to_str().unwrap(), &text);
            "valid"
        };
        fixed.write(Path::new(scope).join(name).to_str().unwrap(), text);
        assert!(records.insert(name.clone(), row).is_none());
    }
    lint(&fixed, &mut records);
    for (name, row) in &records {
        let original = fs::read(root.join(name)).unwrap();
        if let Some(reason) = &row.refusal {
            assert_eq!(row.safe, 0);
            check_refusal(&fixed, name, reason, &original);
        } else {
            let source = std::str::from_utf8(&original).unwrap();
            let edited = fs::read_to_string(fixed.0.join("valid").join(name)).unwrap();
            assert_eq!(source != edited, row.safe > 0, "{}", name.display());
            assert!(
                structure(source, Pass::Fix) == structure(&edited, Pass::Fix),
                "unexpected lint edit in {}",
                name.display()
            );
        }
    }
    format_files(&pristine, &mut records, false);
    format_files(&fixed, &mut records, true);

    let mut baseline = [0; 4];
    let mut count = 0;
    for source in sources.iter().filter(|s| s.baseline) {
        let row = &records[&source.path];
        count += 1;
        assert_eq!(row.combined, "changed");
        assert_eq!(row.safe, row.rules.iter().sum::<usize>());
        for (total, rules) in baseline.iter_mut().zip(row.rules) {
            *total += rules;
        }
    }
    assert_eq!(count, 10);
    assert_eq!(baseline, [860, 2, 36, 262]);
    assert_eq!(baseline.iter().sum::<usize>(), 1160);

    let mut snapshot = String::new();
    let mut ordered = sources;
    ordered.sort_by(|a, b| (a.holdout, &a.path).cmp(&(b.holdout, &b.path)));
    for source in ordered {
        writeln!(snapshot, "{}", records[&source.path].snapshot(&source.path)).unwrap();
    }
    if std::env::var_os("STUFF_PRINT_SSC").is_some() {
        println!("{snapshot}");
    }
    let expected = fs::read_to_string(root.join("expectations.toml")).unwrap();
    let mut lines = expected.lines().filter(|s| !s.starts_with('#'));
    for row in snapshot.lines() {
        assert_eq!(lines.next(), Some(row));
    }
    assert_eq!(lines.next(), None);
}
