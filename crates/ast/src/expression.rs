use lelwel_erabasic_ym::lexer::Token;
use lelwel_erabasic_ym::parser::{Cst, Node, NodeRef, Span};

use crate::generated::Expression;
use crate::generated::{
    BinaryExpr, ExpressionList, ParenExpr, StringLiteral, TernaryExpr, UnaryExpr, VariableAccess,
};
use crate::node::{AstNode, non_trivia_children};

impl<'t> VariableAccess<'t> {
    /// The variable name, without indices.
    pub fn name(&self) -> Option<&'t str> {
        self.cst()
            .match_token(
                non_trivia_children(self.cst(), self.syntax()).next()?,
                Token::Identifier,
            )
            .map(|(text, _)| text)
    }
}

impl<'t> ExpressionList<'t> {
    pub fn expressions(&self) -> impl Iterator<Item = Expression<'t>> + 't {
        let cst = self.cst();
        non_trivia_children(cst, self.syntax()).filter_map(move |n| Expression::cast(n, cst))
    }
}

impl<'t> BinaryExpr<'t> {
    pub fn lhs(&self) -> Option<Expression<'t>> {
        non_trivia_children(self.cst(), self.syntax())
            .next()
            .and_then(|n| Expression::cast(n, self.cst()))
    }

    pub fn operator(&self) -> Option<OperatorToken<'t>> {
        non_trivia_children(self.cst(), self.syntax())
            .nth(1)
            .and_then(|n| OperatorToken::cast(n, self.cst()))
    }

    pub fn rhs(&self) -> Option<Expression<'t>> {
        non_trivia_children(self.cst(), self.syntax())
            .nth(2)
            .and_then(|n| Expression::cast(n, self.cst()))
    }
}

impl<'t> UnaryExpr<'t> {
    pub fn operator(&self) -> Option<OperatorToken<'t>> {
        non_trivia_children(self.cst(), self.syntax())
            .next()
            .and_then(|n| OperatorToken::cast(n, self.cst()))
    }

    pub fn operand(&self) -> Option<Expression<'t>> {
        non_trivia_children(self.cst(), self.syntax())
            .nth(1)
            .and_then(|n| Expression::cast(n, self.cst()))
    }
}

impl<'t> TernaryExpr<'t> {
    pub fn condition(&self) -> Option<Expression<'t>> {
        non_trivia_children(self.cst(), self.syntax())
            .next()
            .and_then(|n| Expression::cast(n, self.cst()))
    }

    pub fn then_branch(&self) -> Option<Expression<'t>> {
        non_trivia_children(self.cst(), self.syntax())
            .nth(2)
            .and_then(|n| Expression::cast(n, self.cst()))
    }

    pub fn else_branch(&self) -> Option<Expression<'t>> {
        non_trivia_children(self.cst(), self.syntax())
            .nth(4)
            .and_then(|n| Expression::cast(n, self.cst()))
    }
}

impl<'t> ParenExpr<'t> {
    pub fn inner(&self) -> Option<Expression<'t>> {
        non_trivia_children(self.cst(), self.syntax()).find_map(|n| Expression::cast(n, self.cst()))
    }
}

impl<'t> StringLiteral<'t> {
    pub fn value(&self) -> Option<&'t str> {
        self.cst()
            .match_token(
                non_trivia_children(self.cst(), self.syntax()).next()?,
                Token::StringConst,
            )
            .map(|(text, _)| text)
    }
}

/// A single operator token (e.g. `+`, `&&`, `~`) inside a unary/binary expression.
#[derive(Debug, Clone, Copy)]
pub struct OperatorToken<'t> {
    node: NodeRef,
    cst: &'t Cst<'t>,
}

impl<'t> OperatorToken<'t> {
    pub(crate) fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
        match cst.get(node) {
            Node::Token(..) => Some(Self { node, cst }),
            Node::Rule(..) => None,
        }
    }

    pub fn token(&self) -> Token {
        match self.cst.get(self.node) {
            Node::Token(token, _) => token,
            Node::Rule(..) => unreachable!("OperatorToken always wraps a token"),
        }
    }

    pub fn text(&self) -> &'t str {
        &self.cst.source()[self.cst.span(self.node)]
    }

    pub fn span(&self) -> Span {
        self.cst.span(self.node)
    }
}
