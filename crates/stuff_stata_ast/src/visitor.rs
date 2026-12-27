use crate::{Expr, InRange, OptionArgument, Plot, Prefix, Stmt, Weight};

pub trait Visitor<'a> {
    fn visit_body(&mut self, body: &'a [Stmt]) {
        for stmt in body {
            self.visit_stmt(stmt);
        }
    }
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        walk_stmt(self, stmt);
    }
    fn visit_expr(&mut self, expr: &'a Expr) {
        walk_expr(self, expr);
    }
    fn visit_weight(&mut self, weight: &'a Weight) {
        if let Some(expr) = &weight.expression {
            self.visit_expr(expr);
        }
    }
    fn visit_prefix(&mut self, _prefix: &'a Prefix) {}
    fn visit_option(&mut self, _option: &'a OptionArgument) {}
    fn visit_plot(&mut self, plot: &'a Plot) {
        if let Some(expr) = &plot.expression {
            self.visit_expr(expr);
        }
        for option in &plot.options {
            self.visit_option(option);
        }
    }
    fn visit_in_range(&mut self, range: &'a InRange) {
        self.visit_expr(&range.first);
        if let Some(last) = &range.last {
            self.visit_expr(last);
        }
    }
}

pub fn walk_stmt<'a, V: Visitor<'a> + ?Sized>(visitor: &mut V, stmt: &'a Stmt) {
    for prefix in stmt.prefixes() {
        visitor.visit_prefix(prefix);
    }
    match stmt {
        Stmt::Program(node) => visitor.visit_body(&node.body),
        Stmt::Block(node) => {
            if let Some(condition) = &node.condition {
                visitor.visit_expr(condition);
            }
            visitor.visit_body(&node.body);
        }
        Stmt::If(node) => {
            if let Some(condition) = &node.condition {
                visitor.visit_expr(condition);
            }
            visitor.visit_stmt(&node.body);
        }
        Stmt::Macro(node) => {
            if let Some(expr) = &node.expression {
                visitor.visit_expr(expr);
            }
        }
        Stmt::Command(node) => {
            if let Some(expr) = &node.expression {
                visitor.visit_expr(expr);
            }
            if let Some(expr) = &node.assignment {
                visitor.visit_expr(expr);
            }
            for weight in &node.weights {
                visitor.visit_weight(weight);
            }
            if let Some(expr) = &node.qualifier {
                visitor.visit_expr(expr);
            }
            if let Some(range) = &node.in_range {
                visitor.visit_in_range(range);
            }
            for plot in &node.plots {
                visitor.visit_plot(plot);
            }
            for option in &node.options {
                visitor.visit_option(option);
            }
        }
        Stmt::Protected(_) | Stmt::Directive(_) => {}
    }
}
pub fn walk_expr<'a, V: Visitor<'a> + ?Sized>(visitor: &mut V, expr: &'a Expr) {
    match expr {
        Expr::UnaryOp(node) => visitor.visit_expr(&node.operand),
        Expr::BinOp(node) => {
            visitor.visit_expr(&node.left);
            visitor.visit_expr(&node.right);
        }
        Expr::Call(node) => {
            visitor.visit_expr(&node.func);
            for arg in &node.arguments {
                visitor.visit_expr(arg);
            }
        }
        Expr::Subscript(node) => {
            visitor.visit_expr(&node.value);
            visitor.visit_expr(&node.slice);
            if let Some(column) = &node.column {
                visitor.visit_expr(column);
            }
        }
        Expr::Group(node) => visitor.visit_expr(&node.expression),
        Expr::Name(_) | Expr::Macro(_) | Expr::Literal(_) | Expr::Opaque(_) => {}
    }
}
