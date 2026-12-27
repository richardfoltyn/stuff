use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::{Mod, Weight, token::TokenKind, visitor::Visitor};
use stuff_stata_parser::Parsed;

#[derive(Default)]
struct WeightNames(Vec<TextRange>);

impl<'a> Visitor<'a> for WeightNames {
    fn visit_weight(&mut self, weight: &'a Weight) {
        self.0.extend(&weight.names);
    }
}

/// Normalize only the AST fields editable by the current rules. Compare every
/// other token literally, including trivia and command boundaries.
fn normalized<'a>(
    parsed: &'a Parsed<Mod>,
    source: &'a str,
) -> impl Iterator<Item = (TokenKind, &'a str)> {
    let Mod::Module(module) = parsed.syntax();
    let mut names = WeightNames::default();
    names.visit_body(&module.body);
    let mut names = names.0.into_iter().peekable();
    parsed.tokens().iter().map(move |token| {
        let spelling = &source[token.range()];
        let text = if names.next_if_eq(&token.range()).is_some() {
            Weight::canonical_name(spelling).unwrap_or(spelling)
        } else {
            spelling
        };
        (token.kind(), text)
    })
}

pub(crate) fn equivalent(
    before: &Parsed<Mod>,
    original: &str,
    after: &Parsed<Mod>,
    modified: &str,
) -> bool {
    normalized(before, original).eq(normalized(after, modified))
}

#[cfg(test)]
mod tests {
    use super::*;
    use stuff_stata_parser::{ParseOptions, parse_unchecked};

    #[test]
    fn only_weight_type_expansions_preserve_the_operation() {
        let original = "su x [aw=y[pw]] // aw";
        let parse = |s| parse_unchecked(s, ParseOptions::default());
        let before = parse(original);
        let same = |s| equivalent(&before, original, &parse(s), s);
        assert!(same("su x [aweight=y[pw]] // aw"));
        assert!(!same("su x [fweight=y[pw]] // aw"));
        assert!(!same("su x [aw=y[pweight]] // aw"));
        assert!(!same("su x [aw=y[pw]] // aweight"));
    }
}
