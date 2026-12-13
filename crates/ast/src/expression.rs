use syntax::lexer::Token;
use syntax::parser::{Cst, Node, NodeRef};

use crate::generated::Expression;
use crate::generated::{
    BinaryExpr, PostfixExpr, StringLiteral, TernaryExpr, UnaryExpr, VariableAccess,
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

impl<'t> BinaryExpr<'t> {
    pub fn lhs(&self) -> Option<Expression<'t>> {
        non_trivia_children(self.cst(), self.syntax())
            .next()
            .and_then(|n| Expression::cast(n, self.cst()))
    }

    pub fn op_kind(&self) -> Option<BinaryOp> {
        find_operator(self.cst(), self.syntax(), BinaryOp::from_token).map(|(_, kind)| kind)
    }

    /// The operator token, for its span or text.
    pub fn op_token(&self) -> Option<NodeRef> {
        find_operator(self.cst(), self.syntax(), BinaryOp::from_token).map(|(node, _)| node)
    }

    /// The child right after the operator; `None` when the operator is missing.
    pub fn rhs(&self) -> Option<Expression<'t>> {
        let op = self.op_token()?;
        non_trivia_children(self.cst(), self.syntax())
            .skip_while(|&n| n != op)
            .nth(1)
            .and_then(|n| Expression::cast(n, self.cst()))
    }
}

impl<'t> UnaryExpr<'t> {
    pub fn op_kind(&self) -> Option<UnaryOp> {
        find_operator(self.cst(), self.syntax(), UnaryOp::from_token).map(|(_, kind)| kind)
    }

    /// The operator token, for its span or text.
    pub fn op_token(&self) -> Option<NodeRef> {
        find_operator(self.cst(), self.syntax(), UnaryOp::from_token).map(|(node, _)| node)
    }
}

impl<'t> PostfixExpr<'t> {
    pub fn op_kind(&self) -> Option<PostfixOp> {
        find_operator(self.cst(), self.syntax(), PostfixOp::from_token).map(|(_, kind)| kind)
    }

    /// The operator token, for its span or text.
    pub fn op_token(&self) -> Option<NodeRef> {
        find_operator(self.cst(), self.syntax(), PostfixOp::from_token).map(|(node, _)| node)
    }
}

/// Which part of `cond ? then # else` a child of a ternary node belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TernaryPart {
    Condition,
    Then,
    Else,
}

impl<'t> TernaryExpr<'t> {
    /// error recovery leaves a missing operand or separator out of
    /// the CST, so `1 ? # 3` and `1 ? 2 3` would shift every later child.
    fn part(&self, part: TernaryPart) -> Option<Expression<'t>> {
        let cst = self.cst();
        let mut current = TernaryPart::Condition;
        for child in non_trivia_children(cst, self.syntax()) {
            match cst.get(child) {
                Node::Token(Token::Quest, _) if current == TernaryPart::Condition => {
                    current = TernaryPart::Then;
                }
                Node::Token(Token::Hash, _) if current == TernaryPart::Then => {
                    current = TernaryPart::Else;
                }
                _ if current == part => {
                    if let Some(expr) = Expression::cast(child, cst) {
                        return Some(expr);
                    }
                }
                _ => {}
            }
        }
        None
    }

    pub fn condition(&self) -> Option<Expression<'t>> {
        self.part(TernaryPart::Condition)
    }

    /// The expression between `?` and `#`.
    pub fn then_branch(&self) -> Option<Expression<'t>> {
        self.part(TernaryPart::Then)
    }

    /// The expression after `#`; `None` when `#` is missing, even if an
    /// expression follows the then branch (`1 ? 2 3`).
    pub fn else_branch(&self) -> Option<Expression<'t>> {
        self.part(TernaryPart::Else)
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

/// The first direct child that is an operator token.
///
/// Searched rather than taken by position: error recovery leaves a missing
/// operand out of the CST, which would shift the operator's index.
fn find_operator<K>(
    cst: &Cst<'_>,
    node: NodeRef,
    from_token: fn(Token) -> Option<K>,
) -> Option<(NodeRef, K)> {
    non_trivia_children(cst, node).find_map(|child| match cst.get(child) {
        Node::Token(token, _) => from_token(token).map(|kind| (child, kind)),
        Node::Rule(..) => None,
    })
}

/// The operator of an `expression_binary` node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BinaryOp {
    /// `*`
    Mul,
    /// `/`
    Div,
    /// `%`
    Mod,
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `<<`
    Shl,
    /// `>>`
    Shr,
    /// `<`
    Lt,
    /// `>`
    Gt,
    /// `<=`
    Le,
    /// `>=`
    Ge,
    /// `==`
    Eq,
    /// `!=`
    Ne,
    /// `&`
    BitAnd,
    /// `|`
    BitOr,
    /// `^`
    BitXor,
    /// `&&`
    And,
    /// `||`
    Or,
    /// `^^`
    Xor,
    /// `!&`
    Nand,
    /// `!|`
    Nor,
}

impl BinaryOp {
    /// Must stay in sync with the `@expression_binary` alternatives in
    /// `erabasic_ym.llw`.
    pub fn from_token(token: Token) -> Option<Self> {
        Some(match token {
            Token::Star => Self::Mul,
            Token::Slash => Self::Div,
            Token::Percent => Self::Mod,
            Token::Plus => Self::Add,
            Token::Minus => Self::Sub,
            Token::LtLt => Self::Shl,
            Token::GtGt => Self::Shr,
            Token::Lt => Self::Lt,
            Token::Gt => Self::Gt,
            Token::Leq => Self::Le,
            Token::Geq => Self::Ge,
            Token::EqEq => Self::Eq,
            Token::Neq => Self::Ne,
            Token::And => Self::BitAnd,
            Token::Pipe => Self::BitOr,
            Token::Hat => Self::BitXor,
            Token::AndAnd => Self::And,
            Token::PipePipe => Self::Or,
            Token::HatHat => Self::Xor,
            Token::ExclAnd => Self::Nand,
            Token::ExclPipe => Self::Nor,
            _ => return None,
        })
    }
}

/// The operator of an `expression_unary` node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnaryOp {
    /// `+`
    Plus,
    /// `-`
    Neg,
    /// `!`
    Not,
    /// `~`
    BitNot,
    /// prefix `++`
    PreInc,
    /// prefix `--`
    PreDec,
}

impl UnaryOp {
    /// Must stay in sync with the `@expression_unary` alternative in
    /// `erabasic_ym.llw`.
    pub fn from_token(token: Token) -> Option<Self> {
        Some(match token {
            Token::Plus => Self::Plus,
            Token::Minus => Self::Neg,
            Token::Excl => Self::Not,
            Token::Tilde => Self::BitNot,
            Token::PlusPlus => Self::PreInc,
            Token::MinusMinus => Self::PreDec,
            _ => return None,
        })
    }
}

/// The operator of an `expression_postfix` node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PostfixOp {
    /// postfix `++`
    PostInc,
    /// postfix `--`
    PostDec,
}

impl PostfixOp {
    /// Must stay in sync with the `@expression_postfix` alternative in
    /// `erabasic_ym.llw`.
    pub fn from_token(token: Token) -> Option<Self> {
        Some(match token {
            Token::PlusPlus => Self::PostInc,
            Token::MinusMinus => Self::PostDec,
            _ => return None,
        })
    }
}
