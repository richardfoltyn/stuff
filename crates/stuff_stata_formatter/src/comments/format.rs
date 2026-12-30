use crate::{
    StataFormatter,
    builders::{CarriageReturn, Separator},
    verbatim::verbatim,
};
use ruff_formatter::{FormatOptions, prelude::*, write};
use ruff_text_size::{Ranged, TextLen, TextRange, TextSize};
use stuff_stata_ast::{Delimiter, token::TokenKind as K};

/// Never change whether a macro touches the next or previous token. Even
/// punctuation can form part of a name or operator after expansion.
pub(crate) fn between(
    gap: TextRange,
    separator: Separator,
    f: &mut StataFormatter,
) -> FormatResult<()> {
    let source = f.context().source();
    // Unparsed command arguments can observe the exact whitespace between tokens.
    if separator == Separator::Keep {
        verbatim(gap, f);
        return Ok(());
    }
    if f.context().preserve_line_breaks && source[gap].contains(['\n', '\r']) {
        return leading(gap.end(), false, Position::Next, f);
    }
    let tokens = f.context().tokens();
    let left = tokens.partition_point(|t| t.end() <= gap.start());
    let right = tokens.partition_point(|t| t.start() < gap.end());
    // A joined pair of slashes can be two operators or division and
    // a block comment. Inserting a space would start a line comment.
    if source[gap.end().to_usize()..].starts_with("//") {
        verbatim(gap, f);
        return Ok(());
    }
    let touches_macro = left
        .checked_sub(1)
        .is_some_and(|i| tokens[i].kind().is_macro())
        || tokens.get(right).is_some_and(|t| t.kind().is_macro());
    let comments = f.context().comments.in_gap(gap);
    if comments.iter().any(|&r| source[r].trim_end() != "///") {
        // Keep inline block comments and their neighboring gaps byte-exact.
        // An annotated continuation fixes the break, including in an option list.
        if source[gap].contains(['\n', '\r']) {
            return leading(gap.end(), false, Position::Next, f);
        }
        verbatim(gap, f);
        return Ok(());
    }
    if touches_macro {
        if gap.is_empty() {
            return Ok(());
        }
        if separator == Separator::Tight {
            return space().fmt(f);
        }
    }
    // Keep both sides of an operator together if one side is joined to a
    // macro. Normalizing just one gap would leave a half-spaced expression.
    if matches!(separator, Separator::Space | Separator::Soft) && gap.is_empty() {
        let is_operator = |i: usize| {
            tokens
                .get(i)
                .is_some_and(|t| matches!(t.kind(), K::Operator | K::Equal))
        };
        if right >= 2 && is_operator(right - 1) && tokens[right - 2].kind().is_macro()
            || is_operator(right) && tokens.get(right + 1).is_some_and(|t| t.kind().is_macro())
        {
            return Ok(());
        }
    }
    if f.context().preserve_line_breaks && separator == Separator::Soft {
        return space().fmt(f);
    }
    separator.fmt(f)
}

fn comment(range: TextRange, f: &mut StataFormatter) -> FormatResult<()> {
    let raw = &f.context().source()[range];
    if let Some(body) = raw.strip_prefix("//").filter(|s| !s.starts_with('/')) {
        let body = body.trim_matches([' ', '\t']);
        if !body.starts_with("fmt:") && stuff_stata_index::noqa_suffix(body).is_none() {
            token("//").fmt(f)?;
            if !body.is_empty() {
                write!(f, [space(), text(body)])?;
            }
            return Ok(());
        }
    }
    verbatim(range, f);
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Position {
    Next,
    Closing,
    EndOfFile,
}

fn line_gap(
    gap: TextRange,
    keep_indent: bool,
    blank: bool,
    position: Position,
    f: &mut StataFormatter,
) -> FormatResult<()> {
    let source = f.context().source();
    let eof = position == Position::EndOfFile;
    let raw = &source[gap];
    let start =
        gap.start() == TextSize::default() || &source[..gap.start().to_usize()] == "\u{feff}";
    let mut breaks = f
        .context()
        .tokens()
        .in_range(gap)
        .iter()
        .filter(|t| matches!(t.kind(), K::Newline | K::NonLogicalNewline));
    let first = breaks.next();
    if !start {
        if let Some(first) = first {
            if f.context().preserve_line_breaks {
                let last = breaks.next_back().unwrap_or(first);
                verbatim(TextRange::new(first.start(), last.end()), f);
            } else {
                verbatim(first.range(), f);
            }
            if !eof && !f.context().preserve_line_breaks {
                if let Some(next) = breaks.next() {
                    // Do not fuse CR + a blank LF line into one CRLF.
                    if &source[first.range()] == "\r" && &source[next.range()] == "\n" {
                        verbatim(first.range(), f);
                    }
                    verbatim(next.range(), f);
                } else if blank {
                    verbatim(first.range(), f);
                }
            }
        } else if eof {
            if f.context().newline == "\r\n" {
                CarriageReturn.fmt(f)?;
            }
            return hard_line_break().fmt(f);
        } else {
            verbatim(gap, f);
            return Ok(());
        }
    }
    if eof {
        return Ok(());
    }
    if keep_indent {
        let indent = raw.rsplit(['\n', '\r']).next().unwrap();
        verbatim(TextRange::new(gap.end() - indent.text_len(), gap.end()), f);
    } else if !start {
        if f.context().newline != "\r" && raw.trim_end_matches([' ', '\t']).ends_with('\r') {
            let level = f.context().indent_level - usize::from(position == Position::Closing);
            let indent = if f.options().indent_style().is_tab() {
                "\t".repeat(level)
            } else {
                " ".repeat(level * f.options().indent_width().value() as usize)
            };
            text(&indent).fmt(f)?;
        } else {
            hard_line_break().fmt(f)?;
        }
    }
    Ok(())
}

/// Consume the gap between logical statements once, including trailing and
/// standalone comments. The suite owns semicolons on otherwise raw statements.
pub(crate) fn leading(
    end: TextSize,
    mut blank: bool,
    position: Position,
    f: &mut StataFormatter,
) -> FormatResult<()> {
    let source = f.context().source();
    let mut cursor = f.context().cursor;
    let tokens = f.context().tokens().in_range(TextRange::new(cursor, end));
    for token in tokens {
        let kind = token.kind();
        if matches!(kind, K::Whitespace | K::Newline | K::NonLogicalNewline) {
            continue;
        }
        let gap = TextRange::new(cursor, token.start());
        let raw = &source[gap];
        let own = cursor == TextSize::default()
            || &source[..cursor.to_usize()] == "\u{feff}"
            || raw.contains(['\n', '\r']);
        // Keep continued Mata and Python lines verbatim through the
        // trailing comment, just like the preceding physical lines.
        let continued_code = !own && kind == K::Comment && {
            let all = f.context().tokens();
            let before = all.partition_point(|t| t.end() <= cursor);
            matches!(&all[..before], [.., newline, body]
                if newline.kind() == K::NonLogicalNewline && body.kind() == K::Protected)
        };
        if continued_code || own && stuff_stata_index::is_section_fence(&source[token.range()]) {
            verbatim(TextRange::new(cursor, token.end()), f);
            cursor = token.end();
            blank = false;
            continue;
        }
        let suppressed = f.context().comments.suppressed(token.start());
        let touches_block = gap.is_empty() && source[..cursor.to_usize()].ends_with("*/");
        if suppressed && f.context().comments.suppressed(cursor) {
            verbatim(gap, f);
        } else if kind == K::Comment && !own && !suppressed && !touches_block {
            write!(f, [space(), space()])?;
        } else if kind == K::Continuation && !own && !suppressed && !gap.is_empty() {
            space().fmt(f)?;
        } else {
            line_gap(
                gap,
                suppressed || source[token.range()].starts_with("*!"),
                blank,
                Position::Next,
                f,
            )?;
        }
        if own {
            blank = false;
        }
        if suppressed {
            verbatim(token.range(), f);
        } else {
            comment(token.range(), f)?;
        }
        cursor = token.end();
    }
    let gap = TextRange::new(cursor, end);
    // Adding a final newline inside a comment changes its literal contents.
    if f.context().comments.suppressed(cursor)
        || position == Position::EndOfFile
            && (f.context().comments.off_at_eof
                || tokens.last().is_some_and(|t| {
                    t.kind() == K::BlockCommentToEof
                        || t.kind() == K::StarComment
                            && f.context().delimiter == Delimiter::Semicolon
                }))
    {
        verbatim(gap, f);
    } else {
        line_gap(
            gap,
            f.context().comments.suppressed(end),
            blank,
            position,
            f,
        )?;
    }
    f.context_mut().cursor = end;
    Ok(())
}
