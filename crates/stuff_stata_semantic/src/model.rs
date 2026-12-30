use crate::binding::{OptionBinding, bindings, resolve_option};
use ruff_text_size::{Ranged, TextRange};
use std::collections::{HashMap, HashSet};
use stuff_stata_ast::{
    BlockKind, Expr, ModModule, Stmt, StmtCommand, Weight,
    token::{Token, TokenKind, Tokens},
    visitor::{Visitor, walk_stmt},
};
use stuff_stata_stdlib::{
    builtins,
    options::{self, Variant},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameKind {
    Command,
    Prefix { stripped: bool },
    Subcommand,
    Option,
    Weight { declaration: bool },
}

/// A macro may expand to any text, including an empty string. Only the
/// literal ends of a computed name can rule out a collision at a call site.
#[derive(Debug, Hash, PartialEq, Eq)]
struct UnresolvedProgram<'a> {
    prefix: &'a str,
    suffix: &'a str,
}

impl<'a> UnresolvedProgram<'a> {
    fn from_tokens(parts: &[Token], source: &'a str) -> Option<Self> {
        if matches!(parts, [name] if name.kind() == TokenKind::Name) {
            return None;
        }
        let literal = |part: Option<&Token>| match part {
            Some(t) if matches!(t.kind(), TokenKind::Name | TokenKind::Number) => {
                &source[t.range()]
            }
            _ => "",
        };
        Some(Self {
            prefix: literal(parts.first()),
            suffix: literal(parts.last()),
        })
    }
}

/// Program names are visible across program bodies. Collect them before
/// resolving any call, including calls preceding the definition.
#[derive(Debug)]
pub struct SemanticModel<'a> {
    source: &'a str,
    tokens: &'a Tokens,
    programs: HashMap<&'a str, Option<Vec<OptionBinding>>>,
    // Index literal ends by their byte lengths. The number of lookups at a
    // call site depends on the lengths present, not the number of programs.
    unresolved: HashMap<(usize, usize), HashSet<UnresolvedProgram<'a>>>,
}

impl<'a> Visitor<'a> for SemanticModel<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::Program(program) = stmt {
            let parts = self.tokens.in_range(program.name);
            if let Some(pattern) = UnresolvedProgram::from_tokens(parts, self.source) {
                self.unresolved
                    .entry((pattern.prefix.len(), pattern.suffix.len()))
                    .or_default()
                    .insert(pattern);
            } else {
                self.programs
                    .entry(&self.source[program.name])
                    .and_modify(|table| *table = None)
                    .or_insert_with(|| bindings(program, self.source, self.tokens));
            }
        }
        walk_stmt(self, stmt);
    }
    fn visit_expr(&mut self, _: &'a Expr) {}
}

impl<'a> SemanticModel<'a> {
    #[must_use]
    pub fn new(module: &'a ModModule, tokens: &'a Tokens, source: &'a str) -> Self {
        let mut model = Self {
            source,
            tokens,
            programs: HashMap::new(),
            unresolved: HashMap::new(),
        };
        model.visit_body(&module.body);
        model
    }

    /// Visit both abbreviated and canonical names. The fixer re-resolves
    /// these positions on the new parse, independently of enabled rules.
    pub fn resolve_names<'m>(
        &'m self,
        module: &ModModule,
        emit: impl FnMut(NameKind, TextRange, &'m str),
    ) {
        Resolver {
            model: self,
            emit,
            live: HashSet::new(),
            nested: false,
        }
        .visit_body(&module.body);
    }

    fn unresolved_shadow(&self, spelling: &str, target: &str) -> bool {
        self.unresolved.iter().any(|(&(left, right), patterns)| {
            let matches = |name: &str| {
                if left + right > name.len() {
                    return false;
                }
                let (Some(prefix), Some(suffix)) =
                    (name.get(..left), name.get(name.len() - right..))
                else {
                    return false;
                };
                patterns.contains(&UnresolvedProgram { prefix, suffix })
            };
            matches(spelling) || spelling != target && matches(target)
        })
    }

    #[must_use]
    pub fn shadowed(&self, spelling: &str, target: &str) -> bool {
        self.programs.contains_key(spelling)
            || self.programs.contains_key(target)
            || self.unresolved_shadow(spelling, target)
    }

    fn variant(&self, command: &StmtCommand, name: &str) -> Option<Variant> {
        if !command.opaque.is_empty() || command.options.is_empty() {
            return None;
        }
        // A macro before the options can supply a comma, a different
        // subcommand or a different varlist. Arguments themselves are opaque.
        let start = command.name.end();
        let end = command.options[0].start();
        if self
            .tokens
            .in_range(TextRange::new(start, end))
            .iter()
            .any(|t| t.kind().is_macro())
        {
            return None;
        }
        if name == "tabulate" {
            if command
                .options
                .iter()
                .any(|o| o.argument.is_some() && "summarize".starts_with(&self.source[o.name]))
            {
                return None;
            }
            let mut vars = self
                .tokens
                .in_range(command.varlist?)
                .iter()
                .filter(|t| !t.kind().is_trivia());
            let first = vars.next()?;
            if first.kind() != TokenKind::Name {
                return None;
            }
            return match (vars.next(), vars.next()) {
                (None, _) => Some(Variant::OneWay),
                (Some(t), None) if t.kind() == TokenKind::Name => Some(Variant::TwoWay),
                _ => None,
            };
        }
        Some(if command.using.is_some() {
            Variant::Using
        } else {
            Variant::Default
        })
    }
}

struct Resolver<'m, F> {
    model: &'m SemanticModel<'m>,
    emit: F,
    // File-wide shadows can veto a change. Only a preceding, unconditional
    // declaration can authorize one, and only while it is still live.
    live: HashSet<&'m str>,
    nested: bool,
}

impl<'m, F: FnMut(NameKind, TextRange, &'m str)> Resolver<'m, F> {
    fn invalidate_programs(&mut self, command: &StmtCommand) {
        if self.live.is_empty() {
            return;
        }
        let source = self.model.source;
        let spelling = &source[command.name];
        if spelling.contains("/*") {
            // A split name can still execute as clear or program drop.
            self.live.clear();
            return;
        }
        let args = command
            .arguments
            .map_or(&[][..], |r| self.model.tokens.in_range(r));
        let dynamic = args
            .iter()
            .any(|token| token.kind().is_macro() || token.kind() == TokenKind::BlockComment);
        match builtins::command(spelling).unwrap_or(spelling) {
            "program" if dynamic => self.live.clear(),
            "program" if command.subcommand.is_some_and(|s| &source[s] == "drop") => {
                for token in args.iter().skip(1) {
                    let name = &source[token.range()];
                    if name == "_all" {
                        self.live.clear();
                    } else {
                        self.live.remove(name);
                    }
                }
            }
            "clear"
                if dynamic
                    || args
                        .first()
                        .is_some_and(|t| matches!(&source[t.range()], "all" | "programs")) =>
            {
                self.live.clear();
            }
            "do" | "run" | "include" | "discard" => self.live.clear(),
            // A user program with an unmodeled body may itself clear or
            // reload programs. Do not rely on earlier bindings afterwards.
            _ if self
                .model
                .programs
                .get(spelling)
                .is_some_and(Option::is_none) =>
            {
                self.live.clear();
            }
            _ => {}
        }
    }

    fn keyword(&mut self, range: TextRange) {
        let word = &self.model.source[range];
        if let Some(full) = builtins::command(word)
            && !self.model.shadowed(word, full)
        {
            (self.emit)(NameKind::Command, range, full);
        }
    }

    fn command(&mut self, command: &StmtCommand) {
        let model = self.model;
        if command
            .opaque
            .iter()
            .any(|range| range.contains_range(command.name))
        {
            return;
        }
        let spelling = &model.source[command.name];
        let name = builtins::command(spelling).unwrap_or(spelling);
        // A computed name can also collide with a static local binding.
        // Weight lists in syntax declarations are independent of calls.
        if name != "syntax" && model.unresolved_shadow(spelling, name) {
            return;
        }
        let local = model.programs.get(spelling);
        if local.is_some() || model.programs.contains_key(name) {
            // Neither a wrapper nor its target is necessarily the built-in.
            if let Some(Some(table)) = local
                && !self.nested
                && self.live.contains(spelling)
                && builtins::command(spelling).is_none()
                && model.variant(command, spelling).is_some()
            {
                for option in &command.options {
                    if let Some(full) =
                        resolve_option(table, &model.source[option.name], option.argument.is_some())
                    {
                        (self.emit)(NameKind::Option, option.name, full);
                    }
                }
            }
            return;
        }

        self.keyword(command.name);
        let subcommand = command.subcommand.and_then(|range| {
            let full = builtins::subcommand(name, &model.source[range])?;
            (self.emit)(NameKind::Subcommand, range, full);
            Some(full)
        });
        for weight in &command.weights {
            self.visit_weight(weight);
        }
        if name == "syntax" {
            return;
        }
        let Some(variant) = model.variant(command, name) else {
            return;
        };
        for option in &command.options {
            if let Some(full) = options::option(
                name,
                subcommand,
                variant,
                &model.source[option.name],
                option.argument.is_some(),
            ) {
                (self.emit)(NameKind::Option, option.name, full);
            }
        }
    }
}

impl<'a, 'm, F: FnMut(NameKind, TextRange, &'m str)> Visitor<'a> for Resolver<'m, F> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        let source = self.model.source;
        let dynamic = |range| {
            self.model
                .tokens
                .in_range(range)
                .iter()
                .any(|t| t.kind().is_macro())
        };
        if let Stmt::Command(cmd) = stmt
            && dynamic(cmd.name)
        {
            self.live.clear();
            return;
        }
        // A shadowed prefix receives the entire tail as raw arguments.
        if stmt.prefixes().iter().any(|prefix| {
            let word = &source[prefix.name];
            word.contains("/*")
                || self
                    .model
                    .shadowed(word, builtins::prefix(word).unwrap_or(word))
                || prefix.arguments.is_some_and(dynamic)
        }) {
            self.live.clear();
            return;
        }
        // A prefix like jackknife: can record its entire subcommand in
        // e(cmdline), including modifiers that Stata strips at the start.
        let mut stripped = true;
        for prefix in stmt.prefixes() {
            let spelling = &source[prefix.name];
            let target = builtins::prefix(spelling);
            stripped &= matches!(
                target.unwrap_or(spelling),
                "capture" | "quietly" | "noisily" | "version"
            );
            if let Some(target) = target {
                (self.emit)(NameKind::Prefix { stripped }, prefix.name, target);
            }
        }
        match stmt {
            Stmt::Command(command) => {
                self.invalidate_programs(command);
                self.command(command);
                return;
            }
            Stmt::Program(program) if !self.model.shadowed(&source[program.keyword], "program") => {
                self.keyword(program.keyword);
                let name = &source[program.name];
                if !self.nested
                    && program.prefixes.is_empty()
                    && self.model.programs.get(name).is_some_and(Option::is_some)
                {
                    self.live.insert(name);
                }
                if let Some(define) = program.define
                    && builtins::subcommand("program", &source[define]) == Some("define")
                {
                    (self.emit)(NameKind::Subcommand, define, "define");
                }
            }
            Stmt::Block(block) if block.kind == BlockKind::Forvalues => self.keyword(block.keyword),
            Stmt::Macro(definition) => self.keyword(definition.keyword),
            // The opaque conditional tail could invoke a shadowed prefix.
            Stmt::Protected(node) if node.ambiguous => self.live.clear(),
            _ => {}
        }
        let nested = std::mem::replace(&mut self.nested, true);
        walk_stmt(self, stmt);
        self.nested = nested;
    }

    fn visit_weight(&mut self, weight: &'a Weight) {
        for &range in &weight.names {
            if let Some(full) = Weight::canonical_name(&self.model.source[range]) {
                (self.emit)(
                    NameKind::Weight {
                        declaration: weight.declaration,
                    },
                    range,
                    full,
                );
            }
        }
    }
    fn visit_expr(&mut self, _: &'a Expr) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unresolved_names_require_nonoverlapping_literals() {
        let tokens = Tokens::new(vec![]);
        let module = ModModule {
            body: vec![],
            range: TextRange::default(),
        };
        let mut model = SemanticModel::new(&module, &tokens, "");
        for (prefix, suffix) in [("su", "um"), ("", "ess"), ("α", ""), ("é", "x")] {
            model
                .unresolved
                .entry((prefix.len(), suffix.len()))
                .or_default()
                .insert(UnresolvedProgram { prefix, suffix });
        }
        assert!(!model.shadowed("sum", "summarize"));
        assert!(model.shadowed("suum", "suum"));
        assert!(model.shadowed("reg", "regress"));
        assert!(model.shadowed("α", "α"));
        assert!(model.shadowed("é12x", "é12x"));
        assert!(!model.shadowed("⇒", "⇒"));
    }
}
