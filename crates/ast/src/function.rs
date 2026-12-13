use syntax::lexer::Token;
use syntax::parser::Span;

use crate::generated::{Argument, Expression, FunctionBody, MarkedLine, ReturnStatement};
use crate::node::{AstNode, non_trivia_children};

impl<'t> Argument<'t> {
    /// The variable name (`ARG`, `ARGS`, a `#DIM`-ed local, ...).
    pub fn name(&self) -> Option<&'t str> {
        Some(self.variable()?.name_ref()?.text())
    }

    /// The default value expression after `=`, if any.
    pub fn default(&self) -> Option<Expression<'t>> {
        let cst = self.cst();
        non_trivia_children(cst, self.syntax())
            .skip_while(|n| cst.match_token(*n, Token::Eq).is_none())
            .skip(1)
            .find_map(|n| Expression::cast(n, cst))
    }
}

impl FunctionBody<'_> {
    /// The span from the first to the last line that carries code, or `None`
    /// for a body without any.
    ///
    /// Blank and comment-only lines (and `[SKIPSTART]` regions) at either end
    /// are left out. The parser attaches the lines between two functions to
    /// the body of the first, but they usually belong to the second: a
    /// comment there typically documents the function that follows it.
    pub fn content_span(&self) -> Option<Span> {
        let mut children = non_trivia_children(self.cst(), self.syntax());
        let first = self.cst().span(children.next()?);
        let last = children
            .last()
            .map_or(first.clone(), |n| self.cst().span(n));
        Some(first.start..last.end)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndFunctionKeyword {
    Return,
    ReturnF,
}

impl<'t> ReturnStatement<'t> {
    pub fn keyword(&self) -> Option<EndFunctionKeyword> {
        let first = non_trivia_children(self.cst(), self.syntax()).next()?;
        if self.cst().match_token(first, Token::Return).is_some() {
            Some(EndFunctionKeyword::Return)
        } else if self.cst().match_token(first, Token::ReturnF).is_some() {
            Some(EndFunctionKeyword::ReturnF)
        } else {
            None
        }
    }
}

impl<'t> MarkedLine<'t> {
    /// `true` for `;#;` (debug mode only), `false` for `;!;`.
    pub fn is_debug(&self) -> bool {
        non_trivia_children(self.cst(), self.syntax())
            .next()
            .is_some_and(|n| {
                self.cst()
                    .match_token(n, Token::DebugCommentMarker)
                    .is_some()
            })
    }
}
