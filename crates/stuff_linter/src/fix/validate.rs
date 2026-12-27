use crate::rules::comments::rules::star_comments;
use ruff_text_size::Ranged;
use std::collections::HashMap;
use stuff_stata_ast::{Mod, token::TokenKind};
use stuff_stata_parser::Parsed;
use stuff_stata_semantic::SemanticModel;

/// Require a one-to-one token correspondence, including whitespace, logical
/// boundaries and protected regions. Only a complete, forward expansion in
/// the same semantic position or the exact comment marker edit is legal.
pub(crate) fn equivalent(
    before: &Parsed<Mod>,
    original: &str,
    after: &Parsed<Mod>,
    modified: &str,
) -> bool {
    if before.tokens().len() != after.tokens().len() {
        return false;
    }
    let Mod::Module(old) = before.syntax();
    let Mod::Module(new) = after.syntax();
    let model = SemanticModel::new(old, before.tokens(), original);
    let mut names = HashMap::new();
    model.resolve_names(old, |kind, range, full| {
        if &original[range] != full {
            names.insert(range, (kind, full));
        }
    });
    let updated = SemanticModel::new(new, after.tokens(), modified);
    let mut resolved = HashMap::new();
    updated.resolve_names(new, |kind, range, full| {
        resolved.insert(range, (kind, full));
    });
    let mut comments = star_comments(before.tokens(), original).peekable();
    before.tokens().iter().zip(after.tokens()).all(|(a, b)| {
        let first = &original[a.range()];
        let second = &modified[b.range()];
        if a.kind() == TokenKind::StarComment {
            let eligible = comments.next_if(|(range, _)| *range == a.range());
            return (b.kind() == a.kind() && first == second)
                || (b.kind() == TokenKind::Comment
                    && eligible.is_some_and(|(_, marker)| {
                        second.strip_prefix(marker) == Some(&first[1..])
                    }));
        }
        a.kind() == b.kind()
            && (first == second
                || names.get(&a.range()).is_some_and(|&(kind, full)| {
                    full == second && resolved.get(&b.range()) == Some(&(kind, full))
                }))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use stuff_stata_parser::{ParseOptions, parse_unchecked};

    #[test]
    fn weight_type_expansions_preserve_the_operation() {
        let original = "su x [aw=y[pw]] // aw";
        let parse = |s| parse_unchecked(s, ParseOptions::default());
        let before = parse(original);
        let same = |s| equivalent(&before, original, &parse(s), s);
        assert!(same("su x [aweight=y[pw]] // aw"));
        assert!(!same("su x [fweight=y[pw]] // aw"));
        assert!(!same("su x [aw=y[pweight]] // aw"));
        assert!(!same("su x [aw=y[pw]] // aweight"));
    }
    #[test]
    fn require_exact_edits_in_resolved_positions() {
        let original = "*note\nqui sum reg, d\n";
        let parse = |s| parse_unchecked(s, ParseOptions::default());
        let before = parse(original);
        let same = |s| equivalent(&before, original, &parse(s), s);
        assert!(same("// note\nquietly summarize reg, detail\n"));
        assert!(!same("//note\nqui sum reg, d\n"));
        assert!(!same("// note\nquietly summarize regress, detail\n"));
        assert!(!same("*note\nqui sum reg, display\n"));
        assert!(!same("*note\nqui summ reg, d\n"));
        assert!(!same("*note\nqui sum  reg, d\n"));
        for (a, b) in [
            ("*! meta", "// ! meta"),
            ("* fmt: on", "// fmt: on"),
            ("*fmt:off", "// fmt:off"),
            ("#d ;\n* note;", "#d ;\n// note;"),
            ("syntax [, Detail]", "syntax [, detail]"),
            ("reg y x, l(reg)", "reg y x, l(regress)"),
            ("label va x", "label variable x"),
        ] {
            assert!(!equivalent(&parse(a), a, &parse(b), b));
        }
    }
}
