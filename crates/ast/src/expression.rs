use lelwel_erabasic_ym::lexer::Token;
use lelwel_erabasic_ym::parser::{Cst, Node, NodeRef, Rule, Span};

use crate::node::{AstNode, ast_node, non_trivia_children};

ast_node!(BinaryExpr, Rule::ExpressionBinary);
ast_node!(UnaryExpr, Rule::ExpressionUnary);
ast_node!(TernaryExpr, Rule::ExpressionTernary);
ast_node!(ParenExpr, Rule::ExpressionParenthesis);
ast_node!(StringLiteral, Rule::StringLiteral);
ast_node!(NumericLiteral, Rule::NumericLiteral);
ast_node!(ExpressionList, Rule::ExpressionList);
ast_node!(VariableAccess, Rule::VariableAccess);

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
    fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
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

/// A parsed `expression`. Only the alternatives the AST covers so far are
/// listed; the others (identifiers, FORM strings, ...) fail to cast.
#[derive(Debug, Clone, Copy)]
pub enum Expression<'t> {
    Binary(BinaryExpr<'t>),
    Unary(UnaryExpr<'t>),
    Ternary(TernaryExpr<'t>),
    Parenthesis(ParenExpr<'t>),
    StringLiteral(StringLiteral<'t>),
    NumericLiteral(NumericLiteral<'t>),
}

impl<'t> Expression<'t> {
    pub fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
        BinaryExpr::cast(node, cst)
            .map(Self::Binary)
            .or_else(|| UnaryExpr::cast(node, cst).map(Self::Unary))
            .or_else(|| TernaryExpr::cast(node, cst).map(Self::Ternary))
            .or_else(|| ParenExpr::cast(node, cst).map(Self::Parenthesis))
            .or_else(|| StringLiteral::cast(node, cst).map(Self::StringLiteral))
            .or_else(|| NumericLiteral::cast(node, cst).map(Self::NumericLiteral))
    }

    pub fn syntax(&self) -> NodeRef {
        match self {
            Self::Binary(n) => n.syntax(),
            Self::Unary(n) => n.syntax(),
            Self::Ternary(n) => n.syntax(),
            Self::Parenthesis(n) => n.syntax(),
            Self::StringLiteral(n) => n.syntax(),
            Self::NumericLiteral(n) => n.syntax(),
        }
    }

    pub fn cst(&self) -> &'t Cst<'t> {
        match self {
            Self::Binary(n) => n.cst(),
            Self::Unary(n) => n.cst(),
            Self::Ternary(n) => n.cst(),
            Self::Parenthesis(n) => n.cst(),
            Self::StringLiteral(n) => n.cst(),
            Self::NumericLiteral(n) => n.cst(),
        }
    }

    pub fn span(&self) -> Span {
        self.cst().span(self.syntax())
    }

    pub fn text(&self) -> &'t str {
        &self.cst().source()[self.span()]
    }
}
