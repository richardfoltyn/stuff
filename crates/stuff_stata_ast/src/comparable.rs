use crate::Expr;

/// Structural equality across parses. A source slice is necessary because
/// opaque expressions store only a range, not their spelling.
#[derive(Debug, Clone, Copy)]
pub struct ComparableExpr<'a>(pub &'a Expr, pub &'a str);

impl PartialEq for ComparableExpr<'_> {
    fn eq(&self, other: &Self) -> bool {
        let left = |expr| Self(expr, self.1);
        let right = |expr| Self(expr, other.1);
        match (self.0, other.0) {
            (Expr::Group(a), Expr::Group(b)) => left(&a.expression) == right(&b.expression),
            (Expr::Name(a), Expr::Name(b)) => a.id == b.id,
            (Expr::Literal(a), Expr::Literal(b)) => a.value == b.value,
            (Expr::Macro(a), Expr::Macro(b)) => a.spelling == b.spelling,
            (Expr::UnaryOp(a), Expr::UnaryOp(b)) => {
                a.op == b.op && left(&a.operand) == right(&b.operand)
            }
            (Expr::BinOp(a), Expr::BinOp(b)) => {
                a.op == b.op && left(&a.left) == right(&b.left) && left(&a.right) == right(&b.right)
            }
            (Expr::Call(a), Expr::Call(b)) => {
                left(&a.func) == right(&b.func)
                    && a.arguments
                        .iter()
                        .map(left)
                        .eq(b.arguments.iter().map(right))
            }
            (Expr::Subscript(a), Expr::Subscript(b)) => {
                left(&a.value) == right(&b.value)
                    && left(&a.slice) == right(&b.slice)
                    && a.column.as_deref().map(left) == b.column.as_deref().map(right)
            }
            (Expr::Opaque(a), Expr::Opaque(b)) => self.1[a.range] == other.1[b.range],
            _ => false,
        }
    }
}

impl Eq for ComparableExpr<'_> {}
