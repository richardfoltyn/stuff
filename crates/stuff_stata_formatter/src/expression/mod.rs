mod expr_bin_op;
mod expr_call;
mod expr_subscript;
mod expr_unary_op;

use crate::{
    FormatNodeRule, StataFormatter,
    builders::{Separator, piece, punctuation},
    comments::between,
};
use ruff_formatter::prelude::*;
use ruff_text_size::{Ranged, TextRange};
use stuff_stata_ast::Expr;

/// Group each optional break with the following expression. Ruff then
/// measures through the next break, including its marker and any punctuation.
pub(crate) enum FormatExprContinuation {
    BeforeOperator,
    AfterPunctuation(Separator),
}

impl FormatNodeRule<Expr> for FormatExprContinuation {
    fn fmt_fields(&self, node: &Expr, f: &mut StataFormatter) -> FormatResult<()> {
        if let Self::AfterPunctuation(before) = self {
            punctuation(*before, f)?;
        }
        group(&format_with(|f| {
            let after = match self {
                Self::BeforeOperator => {
                    punctuation(Separator::Soft, f)?;
                    Separator::Space
                }
                Self::AfterPunctuation(_) => Separator::Soft,
            };
            FormatExpr(after).fmt_fields(node, f)
        }))
        .fmt(f)
    }
}

pub(crate) struct FormatExpr(pub(crate) Separator);

impl FormatNodeRule<Expr> for FormatExpr {
    fn fmt_fields(&self, node: &Expr, f: &mut StataFormatter) -> FormatResult<()> {
        between(TextRange::new(f.context().cursor, node.start()), self.0, f)?;
        f.context_mut().cursor = node.start();
        match node {
            Expr::BinOp(op) => expr_bin_op::FormatExprBinOp.fmt_fields(op, f),
            Expr::UnaryOp(op) => expr_unary_op::FormatExprUnaryOp.fmt_fields(op, f),
            Expr::Call(call) => expr_call::FormatExprCall.fmt_fields(call, f),
            Expr::Subscript(index) => expr_subscript::FormatExprSubscript.fmt_fields(index, f),
            Expr::Group(inner) => {
                punctuation(Separator::Keep, f)?;
                Self(Separator::Tight).fmt_fields(&inner.expression, f)?;
                punctuation(Separator::Tight, f)
            }
            Expr::Name(_) | Expr::Literal(_) | Expr::Macro(_) | Expr::Opaque(_) => {
                piece(node.range(), Separator::Keep, f)
            }
        }
    }
}
