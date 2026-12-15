use syntax::lexer::Token;
use syntax::parser::{Node, NodeRef};

use crate::BinaryOp;
use crate::generated::{CaseClauseIs, CaseClauseRange, Expression};
use crate::node::{AstNode, non_trivia_children};

impl<'t> CaseClauseRange<'t> {
    /// The expression before `TO`, or the only one of `CASE value`.
    pub fn from(&self) -> Option<Expression<'t>> {
        let cst = self.cst();
        non_trivia_children(cst, self.syntax())
            .take_while(|n| cst.match_token(*n, Token::To).is_none())
            .find_map(|n| Expression::cast(n, cst))
    }

    /// The expression after `TO`; `None` without `TO`.
    pub fn to(&self) -> Option<Expression<'t>> {
        let cst = self.cst();
        non_trivia_children(cst, self.syntax())
            .skip_while(|n| cst.match_token(*n, Token::To).is_none())
            .skip(1)
            .find_map(|n| Expression::cast(n, cst))
    }
}

impl<'t> CaseClauseIs<'t> {
    /// The comparison operator after `IS`.
    ///
    /// `case_is_operator` is a subset of the binary operators: `<`, `>`,
    /// `<=`, `>=`, `==`, `!=`, `&`, `|`, `^`.
    pub fn op_kind(&self) -> Option<BinaryOp> {
        self.op().map(|(_, kind)| kind)
    }

    /// The operator token, for its span or text.
    pub fn op_token(&self) -> Option<NodeRef> {
        self.op().map(|(node, _)| node)
    }

    fn op(&self) -> Option<(NodeRef, BinaryOp)> {
        let cst = self.cst();
        non_trivia_children(cst, self.syntax()).find_map(|n| match cst.get(n) {
            Node::Token(token, _) => BinaryOp::from_token(token).map(|kind| (n, kind)),
            Node::Rule(..) => None,
        })
    }
}
