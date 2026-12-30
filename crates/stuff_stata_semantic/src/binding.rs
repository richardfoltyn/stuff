use ruff_text_size::Ranged;
use stuff_stata_ast::{Stmt, StmtProgram, token::Tokens};
use stuff_stata_stdlib::builtins;

#[derive(Debug)]
pub(super) struct OptionBinding {
    name: String,
    minimum: usize,
    argument: bool,
}

// Permit only simple named locals. Numeric arguments, extended functions
// and nested lookups can expose the original spelling through local 0.
fn reads_raw_arguments(text: &str) -> bool {
    text.contains('$')
        || text.match_indices('`').any(|(i, _)| {
            let Some((name, _)) = text[i + 1..].split_once('\'') else {
                return true;
            };
            !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

/// Only model a single, unconditional syntax declaration. In particular,
/// options passed through '*' and programs inspecting positional arguments
/// can observe the original spelling, even after syntax has parsed them.
pub(super) fn bindings(
    program: &StmtProgram,
    source: &str,
    tokens: &Tokens,
) -> Option<Vec<OptionBinding>> {
    let mut body = program.body.as_slice();
    if let [Stmt::Command(first), rest @ ..] = body
        && &source[first.name] == "version"
    {
        body = rest;
    }
    let [Stmt::Command(syntax), rest @ ..] = body else {
        return None;
    };
    if &source[syntax.name] != "syntax"
        || !syntax.prefixes.is_empty()
        || !syntax.opaque.is_empty()
        || syntax.options.is_empty()
        || tokens
            .in_range(syntax.range)
            .iter()
            .any(|t| t.kind().is_macro())
    {
        return None;
    }
    // Keep this deliberately narrow. Even a second syntax nested in a
    // conditional or a gettoken on local 0 changes the contract.
    for stmt in rest {
        let Stmt::Command(cmd) = stmt else {
            return None;
        };
        if builtins::command(&source[cmd.name]) != Some("display")
            || !cmd.prefixes.is_empty()
            || tokens
                .in_range(cmd.range)
                .iter()
                .any(|t| !t.kind().is_comment() && reads_raw_arguments(&source[t.range()]))
        {
            return None;
        }
    }

    let mut table = Vec::with_capacity(syntax.options.len());
    for option in &syntax.options {
        if let Some(argument) = option.argument {
            // Reject optional arguments and dynamic specifications.
            let spec = source[argument].strip_prefix('(')?.strip_suffix(')')?;
            if !matches!(
                spec.split_whitespace().next()?,
                "integer" | "real" | "string" | "name" | "varname" | "varlist" | "numlist"
            ) {
                return None;
            }
        }
        bind_option(&mut table, &source[option.name], option.argument.is_some())?;
    }
    Some(table)
}

fn bind_option(table: &mut Vec<OptionBinding>, spelling: &str, argument: bool) -> Option<()> {
    if !spelling.is_ascii() || spelling == "no" {
        return None;
    }
    // Every flag accepts both forms. Only a lowercase "no" in the
    // declaration is stripped before computing the base's minimum.
    let base = spelling
        .strip_prefix("no")
        .filter(|_| !argument)
        .unwrap_or(spelling);
    let required = base.bytes().take_while(u8::is_ascii_uppercase).count();
    if base[required..].bytes().any(|c| c.is_ascii_uppercase()) {
        return None;
    }
    let minimum = if required == 0 { base.len() } else { required };
    let name = base.to_ascii_lowercase();
    if !argument {
        table.push(OptionBinding {
            name: format!("no{name}"),
            minimum: 2 + minimum,
            argument: false,
        });
    }
    table.push(OptionBinding {
        name,
        minimum,
        argument,
    });
    Some(())
}

pub(super) fn resolve_option<'a>(
    bindings: &'a [OptionBinding],
    name: &str,
    argument: bool,
) -> Option<&'a str> {
    let unique = |spelling: &str| {
        let mut matches = bindings.iter().filter(|binding| {
            binding.argument == argument
                && binding.minimum <= spelling.len()
                && binding.name.starts_with(spelling)
        });
        let selected = matches.next()?;
        matches.next().is_none().then_some(selected.name.as_str())
    };
    let full = unique(name)?;
    // Expanding fo to foo can also satisfy FOObar's minimum. Stata
    // then uses declaration order, so require both spellings to be unique.
    if full != name {
        unique(full)?;
    }
    Some(full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_negation_preserves_the_base_minimum() {
        for spelling in ["DETAIL", "detail", "noDETAIL", "nodetail"] {
            let mut table = Vec::new();
            bind_option(&mut table, spelling, false).unwrap();
            for name in ["detail", "nodetail"] {
                assert_eq!(resolve_option(&table, name, false), Some(name));
            }
            for name in ["det", "nodet"] {
                assert_eq!(resolve_option(&table, name, false), None);
            }
        }
        let mut table = Vec::new();
        bind_option(&mut table, "Detail", false).unwrap();
        assert_eq!(resolve_option(&table, "nod", false), Some("nodetail"));

        let mut table = Vec::new();
        bind_option(&mut table, "NOdetail", false).unwrap();
        assert_eq!(resolve_option(&table, "no", false), Some("nodetail"));
        assert_eq!(resolve_option(&table, "nono", false), Some("nonodetail"));
        assert_eq!(resolve_option(&table, "detail", false), None);
        assert!(bind_option(&mut table, "no", false).is_none());
    }

    #[test]
    fn options_with_arguments_have_no_implicit_negation() {
        let mut table = Vec::new();
        bind_option(&mut table, "Opt", true).unwrap();
        assert_eq!(resolve_option(&table, "noopt", true), None);
        assert_eq!(resolve_option(&table, "noopt", false), None);

        let mut table = Vec::new();
        bind_option(&mut table, "noopt", true).unwrap();
        assert_eq!(resolve_option(&table, "noopt", true), Some("noopt"));
        assert_eq!(resolve_option(&table, "opt", true), None);
        assert!(bind_option(&mut table, "noOpt", true).is_none());
    }

    #[test]
    fn option_expansion_requires_a_unique_target() {
        let mut table = [
            OptionBinding {
                name: "foobar".into(),
                minimum: 3,
                argument: true,
            },
            OptionBinding {
                name: "foo".into(),
                minimum: 1,
                argument: true,
            },
        ];
        for _ in 0..2 {
            assert_eq!(resolve_option(&table, "fo", true), None);
            assert_eq!(resolve_option(&table, "foo", true), None);
            assert_eq!(resolve_option(&table, "foob", true), Some("foobar"));
            table.reverse();
        }
        table[1].argument = false;
        assert_eq!(resolve_option(&table, "fo", false), Some("foo"));
        assert_eq!(resolve_option(&table, "foo", false), Some("foo"));
        assert_eq!(resolve_option(&table, "foo", true), Some("foobar"));
        assert_eq!(resolve_option(&table, "fo", true), None);
    }
}
