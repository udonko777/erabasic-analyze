use lelwel_erabasic_ym::lexer::Token;
use lelwel_erabasic_ym::parser::{Cst, NodeRef, Rule};

use crate::expression::{Expression, ExpressionList, VariableAccess};
use crate::file::Definition;
use crate::node::{AstNode, ErrorNode, ast_node, non_trivia_children};
use crate::pre_processor::PreProcessor;

ast_node!(Function, Rule::Function);
ast_node!(Argument, Rule::ArgumentDeclaration);
ast_node!(FunctionBody, Rule::FunctionBody);
ast_node!(ReturnStatement, Rule::ReturnStatement);
ast_node!(LineTermination, Rule::LineTermination);
ast_node!(EmptyLine, Rule::EmptyLine);
ast_node!(
    /// A line prefixed with `;!;` or `;#;`, wrapping the line's own node.
    MarkedLine,
    Rule::MarkedLine
);

impl<'t> Function<'t> {
    pub fn name(&self) -> Option<&'t str> {
        self.cst()
            .match_token(
                non_trivia_children(self.cst(), self.syntax()).nth(1)?,
                Token::Identifier,
            )
            .map(|(text, _)| text)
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

#[derive(Debug, Clone, Copy)]
pub enum InnerDefinitionKind<'t> {
    PreProcessor(PreProcessor<'t>),
    ReturnStatement(ReturnStatement<'t>),
    EmptyLine(EmptyLine<'t>),
    MarkedLine(MarkedLine<'t>),
}

impl<'t> InnerDefinitionKind<'t> {
    pub(crate) fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
        PreProcessor::cast(node, cst)
            .map(Self::PreProcessor)
            .or_else(|| ReturnStatement::cast(node, cst).map(Self::ReturnStatement))
            .or_else(|| EmptyLine::cast(node, cst).map(Self::EmptyLine))
            .or_else(|| MarkedLine::cast(node, cst).map(Self::MarkedLine))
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
    pub fn line(&self) -> Option<Definition<'t>> {
        non_trivia_children(self.cst(), self.syntax()).find_map(|n| Definition::cast(n, self.cst()))
    }
}
