//! Bounded offline campaigns with deterministic generation and shrinking.
pub mod checks;
mod generation;

use generation::{choice, newline};
use proptest::{
    prelude::*,
    test_runner::{Config, RngAlgorithm, RngSeed, TestRunner},
};
use ruff_text_size::Ranged;
use stuff_stata_ast::{Mod, Stmt, token::TokenKind};
use stuff_stata_parser::{ParseOptions, parse_module, parse_unchecked};

fn run(seed: u64, inputs: impl Strategy<Value = String>, check: fn(&str)) {
    let mut runner = TestRunner::new(Config {
        cases: 256,
        rng_seed: RngSeed::Fixed(seed),
        rng_algorithm: RngAlgorithm::ChaCha,
        max_shrink_iters: 4096,
        failure_persistence: None,
        ..Config::default()
    });
    runner
        .run(&inputs, |source| {
            check(&source);
            checks::parse_simple(&source);
            checks::combined(&source);
            Ok(())
        })
        .unwrap_or_else(|error| panic!("seed {seed}: {error}"));
}

#[test]
fn macros_and_quotes() {
    run(61001, generation::macros(), |source| {
        let parsed = parse_module(source).unwrap();
        assert!(matches!(
            parsed.suite().as_slice(),
            [Stmt::Macro(_), Stmt::Macro(_), Stmt::Command(_)]
        ));
        assert_eq!(
            parsed
                .tokens()
                .iter()
                .filter(|t| t.kind().is_macro())
                .count(),
            3
        );
        assert_eq!(
            parsed
                .tokens()
                .iter()
                .filter(|t| t.kind() == TokenKind::String)
                .count(),
            2
        );
    });
}

#[test]
fn structured_modules() {
    run(61002, generation::module(), |source| {
        parse_module(source).unwrap();
    });
}

#[test]
fn recovery() {
    run(61003, generation::malformed(), |source| {
        let parsed = parse_unchecked(source, ParseOptions::default());
        assert!(parsed.has_syntax_errors());
        let Mod::Module(module) = parsed.syntax();
        assert_eq!(&source[module.body.last().unwrap().range()], "count");
    });
}

#[test]
fn incomplete_and_arbitrary_input() {
    run(61004, generation::fragments(), |_| {});
}

#[test]
fn suppressions() {
    let inputs = (
        newline(),
        choice(&["", " ", "\t"]),
        0..100u16,
        any::<bool>(),
    )
        .prop_map(|(nl, indent, n, skip)| {
            let code = format!("{indent}generate   kept={n}");
            let frozen = if skip {
                format!("{code} // fmt: skip")
            } else {
                format!("// fmt: off{nl}{code}{nl}// fmt: on")
            };
            format!("{frozen}{nl}sum x // noqa: ABR001{nl}sum y{nl}generate z=1")
        });
    run(61005, inputs, |source| {
        let frozen = source.split_once("sum x").unwrap().0;
        let formatted = checks::formatter_validity(source);
        assert!(formatted.starts_with(frozen));
        assert!(formatted.contains("generate z = 1"));
        assert_eq!(
            checks::fix_validity(source),
            source.replace("sum y", "summarize y")
        );
    });
}
