use lelwel_erabasic_ym::lexer::Token;
use lelwel_erabasic_ym::parser::Span;

use crate::generated::{
    Argument, EmptyLine, ErrorNode, Expression, ExpressionList, Function, FunctionBody,
    InnerDefinitionKind, LineTermination, MarkedLine, ReturnStatement, VariableAccess,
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

    /// The function's declared arguments (`arguments` is elided in the
    /// grammar, so each `argument_declaration` is a direct child of
    /// `function`).
    pub fn arguments(&self) -> impl Iterator<Item = Argument<'t>> + 't {
        self.children()
    }

    pub fn body(&self) -> Option<FunctionBody<'t>> {
        self.child()
    }
}

impl<'t> Argument<'t> {
    /// The variable name (`ARG`, `ARGS`, a `#DIM`-ed local, ...).
    pub fn name(&self) -> Option<&'t str> {
        self.variable()?.name()
    }

    /// The variable with its indices but without the default value, e.g.
    /// `ARG:1` for `ARG:1 = 0`.
    pub fn variable(&self) -> Option<VariableAccess<'t>> {
        self.child()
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
    /// All recognized items inside the body, in document order.
    ///
    /// `inner_definition` is transparent in the grammar, so its alternatives
    /// appear as direct children of `function_body` in the CST. Unrecognized
    /// children (control structures, plain statements) return `None` from
    /// `InnerDefinitionKind::cast` and are skipped here; they will appear in
    /// the `--- uncovered ---` section of the debug output.
    pub fn inner_definitions(&self) -> impl Iterator<Item = InnerDefinitionKind<'t>> + 't {
        let cst = self.cst();
        non_trivia_children(cst, self.syntax())
            .filter_map(move |n| InnerDefinitionKind::cast(n, cst))
    }

    /// `Rule::Error` nodes recovered directly inside the body.
    pub fn errors(&self) -> impl Iterator<Item = ErrorNode<'t>> + 't {
        self.children()
    }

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

    pub fn values(&self) -> Option<ExpressionList<'t>> {
        self.child()
    }

    pub fn line_termination(&self) -> Option<LineTermination<'t>> {
        self.child()
    }
}

impl<'t> EmptyLine<'t> {
    pub fn line_termination(&self) -> Option<LineTermination<'t>> {
        self.child()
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

    /// The marked line's own node.
    pub fn line(&self) -> Option<crate::generated::Definition<'t>> {
        non_trivia_children(self.cst(), self.syntax())
            .find_map(|n| crate::generated::Definition::cast(n, self.cst()))
    }
}
