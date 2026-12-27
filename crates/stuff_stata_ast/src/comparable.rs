use crate::Expr;

/// Structural equality for modeled expressions. Opaque fragments retain their identity.
#[derive(Debug, Clone, Copy)]
pub struct ComparableExpr<'a>(pub &'a Expr);

impl PartialEq for ComparableExpr<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (self.0, other.0) {
            (Expr::Group(a), _) => Self(&a.expression) == *other,
            (_, Expr::Group(b)) => *self == Self(&b.expression),
            (Expr::Name(a), Expr::Name(b)) => a.id == b.id,
            (Expr::Literal(a), Expr::Literal(b)) => a.value == b.value,
            (Expr::Macro(a), Expr::Macro(b)) => a.spelling == b.spelling,
            (Expr::UnaryOp(a), Expr::UnaryOp(b)) => {
                a.op == b.op && Self(&a.operand) == Self(&b.operand)
            }
            (Expr::BinOp(a), Expr::BinOp(b)) => {
                a.op == b.op && Self(&a.left) == Self(&b.left) && Self(&a.right) == Self(&b.right)
            }
            (Expr::Call(a), Expr::Call(b)) => {
                Self(&a.func) == Self(&b.func)
                    && a.arguments
                        .iter()
                        .map(Self)
                        .eq(b.arguments.iter().map(Self))
            }
            (Expr::Subscript(a), Expr::Subscript(b)) => {
                Self(&a.value) == Self(&b.value)
                    && Self(&a.slice) == Self(&b.slice)
                    && a.column.as_deref().map(Self) == b.column.as_deref().map(Self)
            }
            (Expr::Opaque(a), Expr::Opaque(b)) => std::ptr::eq(a, b),
            _ => false,
        }
    }
}
impl Eq for ComparableExpr<'_> {}
