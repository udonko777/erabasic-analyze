use lelwel_erabasic_ym::lexer::Token;
use lelwel_erabasic_ym::parser::{Cst, Node, NodeRef, Rule, Span};

use crate::node::{AstNode, ast_node, non_trivia_children};

ast_node!(BinaryExpr, Rule::ExpressionBinary);
ast_node!(UnaryExpr, Rule::ExpressionUnary);
ast_node!(TernaryExpr, Rule::ExpressionTernary);
ast_node!(ParenExpr, Rule::ExpressionParenthesis);
// `StringConst` is the only `expression` alternative that isn't renamed or
// elided, so it's the only case where a bare `Rule::Expression` node shows
// up in the tree.
ast_node!(StringLiteral, Rule::Expression);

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

/// A bare numeric literal token (`numeric_const` is elided, so it never gets
/// its own rule node — the literal token appears directly as a child).
#[derive(Debug, Clone, Copy)]
pub struct NumericLiteral<'t> {
    node: NodeRef,
    cst: &'t Cst<'t>,
}

impl<'t> NumericLiteral<'t> {
    fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
        match cst.get(node) {
            Node::Token(
                Token::DecimalConst
                | Token::HexConst
                | Token::BinaryConst
                | Token::ScaledPowerOfTwoConst
                | Token::ExponentIntegerConst,
                _,
            ) => Some(Self { node, cst }),
            _ => None,
        }
    }

    pub fn text(&self) -> &'t str {
        &self.cst.source()[self.cst.span(self.node)]
    }

    pub fn span(&self) -> Span {
        self.cst.span(self.node)
    }
}

/// A bare `@ARG`/`@ARGS` argument reference token (`argument_type` is elided).
#[derive(Debug, Clone, Copy)]
pub struct ArgumentRef<'t> {
    node: NodeRef,
    cst: &'t Cst<'t>,
}

impl<'t> ArgumentRef<'t> {
    pub(crate) fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
        match cst.get(node) {
            Node::Token(Token::Argument | Token::ArgumentString, _) => Some(Self { node, cst }),
            _ => None,
        }
    }

    pub fn is_string(&self) -> bool {
        matches!(
            self.cst.get(self.node),
            Node::Token(Token::ArgumentString, _)
        )
    }

    pub fn text(&self) -> &'t str {
        &self.cst.source()[self.cst.span(self.node)]
    }

    pub fn span(&self) -> Span {
        self.cst.span(self.node)
    }
}

/// A parsed `expression`, covering both real rule nodes (binary/unary/
/// ternary/parenthesized/string-literal) and the bare leaf tokens that
/// elision leaves directly in the parent's child list (numeric literals,
/// argument references).
#[derive(Debug, Clone, Copy)]
pub enum Expression<'t> {
    Binary(BinaryExpr<'t>),
    Unary(UnaryExpr<'t>),
    Ternary(TernaryExpr<'t>),
    Parenthesis(ParenExpr<'t>),
    StringLiteral(StringLiteral<'t>),
    NumericLiteral(NumericLiteral<'t>),
    ArgumentRef(ArgumentRef<'t>),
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
            .or_else(|| ArgumentRef::cast(node, cst).map(Self::ArgumentRef))
    }

    pub fn syntax(&self) -> NodeRef {
        match self {
            Self::Binary(n) => n.syntax(),
            Self::Unary(n) => n.syntax(),
            Self::Ternary(n) => n.syntax(),
            Self::Parenthesis(n) => n.syntax(),
            Self::StringLiteral(n) => n.syntax(),
            Self::NumericLiteral(n) => n.node,
            Self::ArgumentRef(n) => n.node,
        }
    }

    pub fn cst(&self) -> &'t Cst<'t> {
        match self {
            Self::Binary(n) => n.cst(),
            Self::Unary(n) => n.cst(),
            Self::Ternary(n) => n.cst(),
            Self::Parenthesis(n) => n.cst(),
            Self::StringLiteral(n) => n.cst(),
            Self::NumericLiteral(n) => n.cst,
            Self::ArgumentRef(n) => n.cst,
        }
    }

    pub fn span(&self) -> Span {
        self.cst().span(self.syntax())
    }

    pub fn text(&self) -> &'t str {
        &self.cst().source()[self.span()]
    }
}
