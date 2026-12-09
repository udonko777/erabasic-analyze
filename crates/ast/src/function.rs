use lelwel_erabasic_ym::lexer::Token;
use lelwel_erabasic_ym::parser::Span;

use crate::generated::{
    Argument, Expression, Function, FunctionBody, InnerDefinitionKind, LineTermination, MarkedLine,
    ReturnStatement,
};
use crate::node::{AstNode, non_trivia_children};

impl<'t> Function<'t> {
    pub fn name(&self) -> Option<&'t str> {
        self.name_token().map(|(text, _)| text)
    }

    /// The span of the name identifier, excluding the leading `@`.
    pub fn name_span(&self) -> Option<Span> {
        self.name_token().map(|(_, span)| span)
    }

    fn name_token(&self) -> Option<(&'t str, Span)> {
        self.cst().match_token(
            non_trivia_children(self.cst(), self.syntax()).nth(1)?,
            Token::Identifier,
        )
    }
}

impl<'t> Argument<'t> {
    /// The variable name (`ARG`, `ARGS`, a `#DIM`-ed local, ...).
    pub fn name(&self) -> Option<&'t str> {
        self.variable()?.name()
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

impl<'t> FunctionBody<'t> {
    /// The function's `RETURN`/`RETURNF` statement, if any.
    pub fn end_function(&self) -> Option<ReturnStatement<'t>> {
        self.inner_definitions().find_map(|kind| match kind {
            InnerDefinitionKind::ReturnStatement(ret) => Some(ret),
            _ => None,
        })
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

impl<'t> LineTermination<'t> {
    pub fn comment(&self) -> Option<&'t str> {
        non_trivia_children(self.cst(), self.syntax())
            .find_map(|n| self.cst().match_token(n, Token::Comment))
            .map(|(text, _)| text)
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
