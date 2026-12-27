use crate::{linter::FixTable, message::Diagnostic, settings::types::UnsafeFixes};
use anyhow::{Result, ensure};
use ruff_diagnostics::IsolationLevel;
use ruff_text_size::Ranged;
use std::collections::HashSet;

pub(crate) mod validate;

pub(crate) struct FixResult {
    pub(crate) code: String,
    pub(crate) fixes: FixTable,
}

/// Apply each fix as a unit. Conflicting fixes are reconsidered on the next parse.
pub(crate) fn fix_file(
    diagnostics: &[Diagnostic],
    source: &str,
    unsafe_fixes: UnsafeFixes,
) -> Result<Option<FixResult>> {
    let mut candidates: Vec<_> = diagnostics
        .iter()
        .filter_map(|diagnostic| {
            let rule = diagnostic.rule()?;
            let fix = diagnostic.fix.as_ref()?;
            fix.applies(unsafe_fixes.required_applicability())
                .then_some((rule, fix))
        })
        .collect();
    if candidates.is_empty() {
        return Ok(None);
    }
    candidates.sort_by_key(|(rule, fix)| (fix.min_start(), *rule));

    let mut isolated = HashSet::new();
    let mut fixes = FixTable::new();
    let mut code = String::with_capacity(source.len());
    let mut last = None;
    for (rule, fix) in candidates {
        if last.is_some_and(|end| fix.min_start() <= Some(end)) {
            continue;
        }
        if let IsolationLevel::Group(id) = fix.isolation()
            && !isolated.insert(id)
        {
            continue;
        }
        for edit in fix.edits() {
            let start = edit.start().to_usize();
            let end = edit.end().to_usize();
            let cursor = last.unwrap_or_default().to_usize();
            ensure!(
                start >= cursor && source.get(start..end).is_some(),
                "Invalid edit in {}",
                rule.noqa_code()
            );
            code.push_str(&source[cursor..start]);
            code.push_str(edit.content().unwrap_or_default());
            last = Some(edit.end());
        }
        *fixes.entry(rule).or_default() += 1;
    }
    code.push_str(&source[last.unwrap_or_default().to_usize()..]);
    Ok(Some(FixResult { code, fixes }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::Rule;
    use ruff_diagnostics::{Edit, Fix};

    fn diagnostic(fix: Fix) -> Diagnostic {
        Diagnostic {
            kind: crate::message::DiagnosticKind::Rule(Rule::AbbreviatedWeight),
            range: fix.edits()[0].range(),
            message: String::new(),
            fix_title: None,
            fix: Some(fix),
        }
    }

    #[test]
    fn defer_overlapping_fixes_atomically() {
        let edit = |a: u32, b: u32| Edit::replacement("X".into(), a.into(), b.into());
        let diagnostics = [
            diagnostic(Fix::safe_edits(edit(2, 4), [edit(6, 7)])),
            diagnostic(Fix::safe_edit(edit(0, 3))),
            diagnostic(Fix::unsafe_edit(edit(5, 6))),
        ];
        let apply = |policy| fix_file(&diagnostics, "abcdefg", policy).unwrap().unwrap();
        let result = apply(UnsafeFixes::Hint);
        assert_eq!(result.code, "Xdefg");
        assert_eq!(result.fixes.values().sum::<usize>(), 1);
        assert_eq!(apply(UnsafeFixes::Enabled).code, "XdeXg");
    }

    #[test]
    fn reject_invalid_edit_and_honor_isolation() {
        let fix = |i: u32| {
            Fix::safe_edit(Edit::deletion(i.into(), (i + 1).into()))
                .isolate(IsolationLevel::Group(1))
        };
        assert!(fix_file(&[diagnostic(fix(1))], "π", UnsafeFixes::Hint).is_err());
        let result = fix_file(
            &[diagnostic(fix(3)), diagnostic(fix(0))],
            "abcd",
            UnsafeFixes::Hint,
        )
        .unwrap()
        .unwrap();
        assert_eq!(result.code, "bcd");
    }
}
