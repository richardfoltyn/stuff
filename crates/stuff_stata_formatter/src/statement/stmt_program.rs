use crate::{
    FormatNodeRule, StataFormatter,
    builders::{Separator, piece},
};
use ruff_formatter::prelude::*;
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::{StmtProgram, token::TokenKind as K};

pub(super) struct FormatStmtProgram;

impl FormatNodeRule<StmtProgram> for FormatStmtProgram {
    fn fmt_fields(&self, node: &StmtProgram, f: &mut StataFormatter) -> FormatResult<()> {
        // A plugin binds a handle in a single statement. Keep its file
        // specification and any adjacent macro references exactly as written.
        let Some(end) = node.end else {
            return piece(node.range, Separator::Keep, f);
        };
        let header = format_with(|f: &mut StataFormatter| {
            // The attribute list is not parsed as command options. Preserve
            // each attribute and the complete (possibly computed) name.
            piece(
                TextRange::new(node.start(), node.keyword.end()),
                Separator::Keep,
                f,
            )?;
            if let Some(define) = node.define {
                piece(define, Separator::Space, f)?;
            }
            piece(node.name, Separator::Space, f)?;
            let mut after_comma = false;
            for token in f
                .context()
                .significant(TextRange::new(node.name.end(), node.header.end()))
            {
                let separator = if token.kind() == K::Comma {
                    Separator::Tight
                } else if after_comma {
                    Separator::Space
                } else {
                    Separator::Keep
                };
                piece(token.range(), separator, f)?;
                after_comma = token.kind() == K::Comma;
            }
            Ok(())
        });
        super::logical_line(node.header, header, f)?;
        super::suite::block(&node.body, end, f)
    }
}
