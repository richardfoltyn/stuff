use super::{Parser, command::group_end, span};
use crate::ParseErrorType;
use ruff_text_size::Ranged;
use stuff_stata_ast::{
    Expr, ExprBinOp, ExprCall, ExprGroup, ExprLiteral, ExprMacro, ExprName, ExprOpaque,
    ExprSubscript, ExprUnaryOp, Operator,
    token::{Token, TokenKind as K},
};

fn binary_operator(text: &str) -> Option<(Operator, u8)> {
    use Operator as Op;
    Some(match text {
        "|" => (Op::Or, 1),
        "&" => (Op::And, 2),
        "==" => (Op::Equal, 3),
        "!=" | "~=" => (Op::NotEqual, 3),
        "<" => (Op::Less, 3),
        "<=" => (Op::LessEqual, 3),
        ">" => (Op::Greater, 3),
        ">=" => (Op::GreaterEqual, 3),
        "+" => (Op::Add, 4),
        "-" => (Op::Sub, 4),
        "*" => (Op::Mult, 5),
        "/" => (Op::Div, 5),
        "^" => (Op::Pow, 7),
        _ => return None,
    })
}

struct ExpressionParser<'a> {
    source: &'a str,
    tokens: &'a [Token],
    position: usize,
    condition_boundary: bool,
}

impl ExpressionParser<'_> {
    fn current(&self) -> Option<Token> {
        self.tokens.get(self.position).copied()
    }
    fn eat(&mut self, kind: K) -> bool {
        if self.current().is_some_and(|token| token.kind() == kind) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn parse_literal(&mut self, token: Token) -> Expr {
        let range = token.range();
        // (0`flag') is false when the flag expands to nothing. Only use
        // the joined term to locate the command. The actual condition
        // remains opaque so edits cannot split the zero from the macro.
        if self.condition_boundary
            && &self.source[range] == "0"
            && let [flag, close, ..] = &self.tokens[self.position..]
            && flag.kind() == K::LocalMacro
            && flag.start() == token.end()
            && close.kind() == K::Rpar
        {
            self.position += 1;
            return Expr::Opaque(ExprOpaque {
                range: range.cover(flag.range()),
            });
        }
        Expr::Literal(ExprLiteral {
            range,
            value: self.source[range].to_owned(),
        })
    }

    fn parse_name(&mut self, token: Token) -> Expr {
        // Only a static time-series prefix has a nonnumeric dot. Keep
        // dotted chains like F.L2.x together as a single operand.
        let mut range = token.range();
        while let [dot, name, ..] = &self.tokens[self.position..]
            && dot.kind() == K::Other
            && &self.source[dot.range()] == "."
            && name.kind() == K::Name
            && dot.start() == range.end()
            && name.start() == dot.end()
        {
            self.position += 2;
            range = range.cover(name.range());
        }
        Expr::Name(ExprName {
            range,
            id: self.source[range].to_owned(),
        })
    }

    fn parse_arguments(&mut self, func: &str, depth: usize) -> Option<Vec<Expr>> {
        let mut arguments = Vec::new();
        if self.eat(K::Rpar) {
            return Some(arguments);
        }
        // Date and time pseudofunctions take a literal. Spaces, colons and
        // separators such as / are part of the date, even in a condition.
        if matches!(func, "d" | "td" | "tc" | "tC" | "tw" | "tm" | "tq" | "th") {
            let end = group_end(self.tokens, self.position - 1);
            if self.tokens[end - 1].kind() != K::Rpar {
                return None;
            }
            let range = span(&self.tokens[self.position..end - 1]);
            self.position = end;
            arguments.push(Expr::Literal(ExprLiteral {
                range,
                value: self.source[range].to_owned(),
            }));
            return Some(arguments);
        }
        loop {
            arguments.push(self.parse_binary_expression_or_higher(1, depth + 1)?);
            if self.eat(K::Rpar) {
                return Some(arguments);
            }
            if !self.eat(K::Comma) {
                return None;
            }
        }
    }

    fn parse_subscript_expression(&mut self, value: Expr, depth: usize) -> Option<Expr> {
        let slice = self.parse_binary_expression_or_higher(1, depth)?;
        let column = if self.eat(K::Comma) {
            Some(Box::new(self.parse_binary_expression_or_higher(1, depth)?))
        } else {
            None
        };
        if !self.eat(K::Rsqb) {
            return None;
        }
        Some(Expr::Subscript(ExprSubscript {
            range: value.range().cover(self.tokens[self.position - 1].range()),
            value: Box::new(value),
            slice: Box::new(slice),
            column,
        }))
    }

    fn parse_binary_expression_or_higher(&mut self, minimum: u8, depth: usize) -> Option<Expr> {
        if depth >= 128 {
            return None;
        }
        let token = self.current()?;
        let text = &self.source[token.range()];
        self.position += 1;
        let mut left = match token.kind() {
            K::Name => self.parse_name(token),
            K::Number | K::String => self.parse_literal(token),
            K::GlobalMacro | K::LocalMacro => Expr::Macro(ExprMacro {
                range: token.range(),
                spelling: text.to_owned(),
            }),
            K::Operator => {
                let op = match text {
                    "+" => Operator::Add,
                    "-" => Operator::Sub,
                    "!" | "~" => Operator::Not,
                    _ => return None,
                };
                let operand = self.parse_binary_expression_or_higher(6, depth + 1)?;
                Expr::UnaryOp(ExprUnaryOp {
                    range: token.range().cover(operand.range()),
                    op,
                    operand: Box::new(operand),
                })
            }
            K::Lpar => {
                let expression = self.parse_binary_expression_or_higher(1, depth + 1)?;
                if !self.eat(K::Rpar) {
                    return None;
                }
                Expr::Group(ExprGroup {
                    range: token.range().cover(self.tokens[self.position - 1].range()),
                    expression: Box::new(expression),
                })
            }
            _ => return None,
        };
        // A time-series operand cannot itself be called or subscripted.
        if matches!(left, Expr::Name(_) | Expr::Macro(_)) && left.end() == token.end() {
            if self
                .current()
                .is_some_and(|next| next.start() == left.end())
                && self.eat(K::Lpar)
            {
                let arguments = self.parse_arguments(text, depth)?;
                left = Expr::Call(ExprCall {
                    range: left.range().cover(self.tokens[self.position - 1].range()),
                    func: Box::new(left),
                    arguments,
                });
            } else if self.eat(K::Lsqb) {
                left = self.parse_subscript_expression(left, depth + 1)?;
            }
        }
        while let Some(next) = self.current() {
            let Some((op, precedence)) = binary_operator(&self.source[next.range()]) else {
                break;
            };
            if precedence < minimum {
                break;
            }
            self.position += 1;
            let right = self.parse_binary_expression_or_higher(precedence + 1, depth + 1)?;
            left = Expr::BinOp(ExprBinOp {
                range: left.range().cover(right.range()),
                left: Box::new(left),
                op,
                right: Box::new(right),
            });
            if self.position > 512 {
                return None;
            }
        }
        Some(left)
    }
}

impl Parser<'_> {
    /// Only accept a fully modeled expression in an otherwise raw argument.
    pub(super) fn try_parse_expression(&self, tokens: &[Token]) -> Option<Expr> {
        let mut parser = ExpressionParser {
            source: self.source,
            tokens,
            position: 0,
            condition_boundary: false,
        };
        let expr = parser.parse_binary_expression_or_higher(1, 0)?;
        (parser.position == tokens.len()).then_some(expr)
    }

    pub(super) fn parse_expression(&mut self, tokens: &[Token]) -> Option<Expr> {
        if tokens.is_empty() {
            return None;
        }
        if let Some(expr) = self.try_parse_expression(tokens) {
            return Some(expr);
        }
        if let Some(last) = tokens.last()
            && last.kind() == K::Operator
            && binary_operator(self.text(*last)).is_some()
        {
            self.error(ParseErrorType::ExpectedExpression, last.range());
        }
        Some(Expr::Opaque(ExprOpaque {
            range: span(tokens),
        }))
    }
}

pub(crate) fn condition_end(source: &str, tokens: &[Token]) -> usize {
    let mut parser = ExpressionParser {
        source,
        tokens,
        position: 0,
        condition_boundary: tokens.first().is_some_and(|t| t.kind() == K::Lpar),
    };
    if parser.parse_binary_expression_or_higher(1, 0).is_none() {
        return tokens.len();
    }
    parser.position
}
