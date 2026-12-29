mod stmt_block;
mod stmt_command;
mod stmt_if;
mod stmt_macro;
mod stmt_program;
pub(crate) mod suite;

use crate::{
    FormatNodeRule, StataFormatContext, StataFormatter,
    builders::{CarriageReturn, Separator, piece},
    comments::{Position, leading},
    options::MagicTrailingSemicolon,
    verbatim::verbatim,
};
use ruff_formatter::prelude::*;
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::{Delimiter, Stmt, token::TokenKind};
use stuff_stata_stdlib::builtins;

struct FormatStmt;

fn protected(mut stmt: &Stmt) -> Option<&stuff_stata_ast::StmtProtected> {
    while let Stmt::If(branch) = stmt {
        stmt = &branch.body;
    }
    if let Stmt::Protected(node) = stmt {
        Some(node)
    } else {
        None
    }
}

impl FormatNodeRule<Stmt> for FormatStmt {
    fn fmt_fields(&self, node: &Stmt, f: &mut StataFormatter) -> FormatResult<()> {
        match node {
            Stmt::Block(block) => stmt_block::FormatStmtBlock.fmt_fields(block, f),
            Stmt::Program(program) => stmt_program::FormatStmtProgram.fmt_fields(program, f),
            Stmt::Directive(directive) => {
                f.context_mut().delimiter = directive.delimiter;
                piece(node.range(), Separator::Keep, f)
            }
            _ if protected(node).is_some() => piece(node.range(), Separator::Keep, f),
            _ => logical_line(node.range(), format_with(|f| simple(node, f)), f),
        }
    }
}

fn simple(node: &Stmt, f: &mut StataFormatter) -> FormatResult<()> {
    let source = f.context().source();
    let name = match node {
        Stmt::Command(c) => c.name,
        Stmt::Macro(m) => m.keyword,
        Stmt::If(i) => return stmt_if::FormatStmtIf.fmt_fields(i, f),
        _ => return piece(node.range(), Separator::Keep, f),
    };
    let spelling = &source[name];
    let shadowed = f
        .context()
        .model
        .shadowed(spelling, builtins::command(spelling).unwrap_or(spelling))
        || node.prefixes().iter().any(|prefix| {
            let word = &source[prefix.name];
            f.context()
                .model
                .shadowed(word, builtins::prefix(word).unwrap_or(word))
                || f.context()
                    .significant(prefix.range)
                    .any(|t| t.kind().is_macro())
        });
    if shadowed
        || matches!(node, Stmt::Command(cmd) if cmd.opaque.iter().any(|range| range.contains_range(cmd.name)))
    {
        return piece(node.range(), Separator::Keep, f);
    }
    match node {
        Stmt::Macro(m) => stmt_macro::FormatStmtMacro.fmt_fields(m, f),
        Stmt::Command(c) => stmt_command::FormatStmtCommand.fmt_fields(c, f),
        _ => unreachable!(),
    }
}

/// Keep each logical line in a single outer group so every continuation is
/// indented exactly once, regardless of the nesting of expressions.
fn logical_line<'a>(
    range: TextRange,
    fields: impl Format<StataFormatContext<'a>>,
    f: &mut StataFormatter<'a, '_, '_>,
) -> FormatResult<()> {
    let context = f.context();
    let tokens = context.tokens();
    let after = tokens.partition_point(|t| t.start() < range.end());
    let mut following = tokens[after..].iter();
    let semicolon = (context.delimiter == Delimiter::Semicolon)
        .then(|| following.find(|t| !t.kind().is_trivia()))
        .flatten()
        .filter(|t| t.kind() == TokenKind::Semicolon);
    let respect = f.options().magic_trailing_semicolon() == MagicTrailingSemicolon::Respect;
    // Comments on either side of the terminator are fine, but a second
    // command on its line means this isn't a standalone semicolon.
    let preserve = respect
        && semicolon.is_some_and(|semi| {
            tokens
                .in_range(TextRange::new(range.end(), semi.start()))
                .iter()
                .any(|t| t.kind() == TokenKind::NonLogicalNewline)
                && following
                    .take_while(|t| {
                        !matches!(
                            t.kind(),
                            TokenKind::Newline
                                | TokenKind::NonLogicalNewline
                                | TokenKind::EndOfFile
                        )
                    })
                    .all(|t| t.kind().is_trivia())
        });
    // A noqa applies to its physical line. A statement may span a noqa,
    // share its line with another command, or end on a separate `; // noqa`
    // line. Reflowing any of these can add or remove a suppression.
    let end = semicolon.map_or(range.end(), Ranged::end);
    if context.comments.suppressed(range.start())
        || context
            .comments
            .intersects_noqa(TextRange::new(range.start(), end))
        || context
            .reads
            .last_cmdline_read()
            .is_some_and(|last| range.start() < last)
    {
        return piece(range, Separator::Keep, f);
    }
    let line = format_with(|f: &mut StataFormatter<'a, '_, '_>| {
        let start = f.elements().len();
        fields.fmt(f)?;
        if f.context().cursor != range.end() {
            return Err(ruff_formatter::FormatError::syntax_error(
                "Unconsumed Stata source",
            ));
        }
        if let Some(semi) = semicolon {
            if preserve {
                leading(semi.start(), false, Position::Next, f)?;
            } else if !f
                .context()
                .comments
                .in_gap(TextRange::new(range.end(), semi.start()))
                .is_empty()
            {
                // Leave the comments and terminator to the surrounding suite.
                return Ok(());
            } else if !respect
                && f.elements()[start..]
                    .iter()
                    .any(|e| matches!(e, FormatElement::Line(_)))
            {
                if_group_breaks(&source_position(end)).fmt(f)?;
                if f.context().newline == "\r\n" {
                    if_group_breaks(&CarriageReturn).fmt(f)?;
                }
                soft_line_break().fmt(f)?;
            }
            verbatim(semi.range(), f);
            f.context_mut().cursor = semi.end();
        }
        Ok(())
    });
    f.context_mut().line_end = end;
    f.context_mut().preserve_line_breaks = preserve;
    let result = group(&indent(&line)).fmt(f);
    f.context_mut().preserve_line_breaks = false;
    result?;
    source_position(end).fmt(f)
}
