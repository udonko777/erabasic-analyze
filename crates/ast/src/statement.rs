use syntax::lexer::Token;
use syntax::parser::NodeRef;

use crate::expression::find_operator;
use crate::generated::{
    AssignmentTailCompound, AssignmentTailIncrement, AssignmentTailSimple, CommandOthers,
};
use crate::node::{AstNode, non_trivia_children};
use crate::{BinaryOp, PostfixOp};

impl<'t> AssignmentTailSimple<'t> {
    /// The raw text after `=`, or `None` when it is empty.
    ///
    /// It runs to the end of the line, including any `;`: whether that starts
    /// a comment depends on the type of the destination.
    pub fn rhs(&self) -> Option<&'t str> {
        let token = self.rhs_token()?;
        Some(&self.cst().source()[self.cst().span(token)])
    }

    /// The right-hand side token, for its span.
    pub fn rhs_token(&self) -> Option<NodeRef> {
        find_token(self, Token::AssignRhs)
    }

    /// The operator token: `=`, or `==`, which is accepted as `=`.
    pub fn op_token(&self) -> Option<NodeRef> {
        find_token(self, Token::Eq).or_else(|| find_token(self, Token::EqEq))
    }
}

impl AssignmentTailCompound<'_> {
    pub fn op_kind(&self) -> Option<CompoundAssignOp> {
        let token = self.op_token()?;
        CompoundAssignOp::from_text(&self.cst().source()[self.cst().span(token)])
    }

    /// The operator token, for its span or text.
    pub fn op_token(&self) -> Option<NodeRef> {
        find_token(self, Token::CompoundAssign).or_else(|| find_token(self, Token::SQuoteEq))
    }
}

impl AssignmentTailIncrement<'_> {
    pub fn op_kind(&self) -> Option<PostfixOp> {
        find_operator(self.cst(), self.syntax(), PostfixOp::from_token).map(|(_, kind)| kind)
    }

    /// The operator token, for its span or text.
    pub fn op_token(&self) -> Option<NodeRef> {
        find_operator(self.cst(), self.syntax(), PostfixOp::from_token).map(|(node, _)| node)
    }
}

impl<'t> CommandOthers<'t> {
    /// The command name as written, e.g. `CALL`.
    pub fn name(&self) -> Option<&'t str> {
        let token = self.name_token()?;
        Some(&self.cst().source()[self.cst().span(token)])
    }

    /// The command name token, for its span.
    pub fn name_token(&self) -> Option<NodeRef> {
        find_token(self, Token::Identifier)
    }
}

/// The first direct child that is a `token`.
fn find_token<'t>(node: &impl AstNode<'t>, token: Token) -> Option<NodeRef> {
    let cst = node.cst();
    non_trivia_children(cst, node.syntax()).find(|n| cst.match_token(*n, token).is_some())
}

/// The operator of an `assignment_tail_compound` node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompoundAssignOp {
    /// `'=`: assigns the values of string expressions.
    String,
    /// `+=` and the like: applies the operator to the old value.
    Binary(BinaryOp),
}

impl CompoundAssignOp {
    /// Must stay in sync with `SQuoteEq` and `CompoundAssign` in
    /// `syntax::lexer::Token`; the latter is one token for all its operators.
    fn from_text(text: &str) -> Option<Self> {
        Some(match text {
            "'=" => Self::String,
            "+=" => Self::Binary(BinaryOp::Add),
            "-=" => Self::Binary(BinaryOp::Sub),
            "*=" => Self::Binary(BinaryOp::Mul),
            "/=" => Self::Binary(BinaryOp::Div),
            "%=" => Self::Binary(BinaryOp::Mod),
            "<<=" => Self::Binary(BinaryOp::Shl),
            ">>=" => Self::Binary(BinaryOp::Shr),
            "&=" => Self::Binary(BinaryOp::BitAnd),
            "|=" => Self::Binary(BinaryOp::BitOr),
            "^=" => Self::Binary(BinaryOp::BitXor),
            _ => return None,
        })
    }
}
