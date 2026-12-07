use lelwel_erabasic_ym::lexer::Token;
use lelwel_erabasic_ym::parser::{Cst, NodeRef, Rule};

use crate::expression::{Expression, ExpressionList, VariableAccess};
use crate::file::Definition;
use crate::node::{AstNode, ErrorNode, ast_node, non_trivia_children};
use crate::pre_processor::PreProcessor;

ast_node!(Function, Rule::Function);
ast_node!(Argument, Rule::ArgumentDeclaration);
ast_node!(FunctionBody, Rule::FunctionBody);
ast_node!(InnerDefinition, Rule::InnerDefinition);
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
    pub fn inner_definitions(&self) -> impl Iterator<Item = InnerDefinition<'t>> + 't {
        self.children()
    }

    /// `Rule::Error` nodes recovered directly inside the body — e.g. an
    /// unrecognized statement like `PRINTL ...`, since no statement grammar
    /// exists yet. Exposed separately from `inner_definitions` so callers
    /// can tell "understood" content apart from "recovered but opaque".
    pub fn errors(&self) -> impl Iterator<Item = ErrorNode<'t>> + 't {
        self.children()
    }

    /// The function's `RETURN`/`RETURNF`/`RETURNFORM` statement, if any.
    /// Nested under an `inner_definition`, so this searches the body's
    /// children rather than taking the first direct child.
    pub fn end_function(&self) -> Option<ReturnStatement<'t>> {
        self.inner_definitions().find_map(|def| match def.kind()? {
            InnerDefinitionKind::ReturnStatement(ret) => Some(ret),
            _ => None,
        })
    }
}

impl<'t> InnerDefinition<'t> {
    pub fn kind(&self) -> Option<InnerDefinitionKind<'t>> {
        non_trivia_children(self.cst(), self.syntax())
            .find_map(|n| InnerDefinitionKind::cast(n, self.cst()))
    }
}

#[derive(Debug, Clone, Copy)]
pub enum InnerDefinitionKind<'t> {
    PreProcessor(PreProcessor<'t>),
    ReturnStatement(ReturnStatement<'t>),
    EmptyLine(EmptyLine<'t>),
}

impl<'t> InnerDefinitionKind<'t> {
    fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
        PreProcessor::cast(node, cst)
            .map(Self::PreProcessor)
            .or_else(|| ReturnStatement::cast(node, cst).map(Self::ReturnStatement))
            .or_else(|| EmptyLine::cast(node, cst).map(Self::EmptyLine))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndFunctionKeyword {
    Return,
    ReturnF,
    ReturnForm,
}

impl<'t> ReturnStatement<'t> {
    pub fn keyword(&self) -> Option<EndFunctionKeyword> {
        let first = non_trivia_children(self.cst(), self.syntax()).next()?;
        if self.cst().match_token(first, Token::Return).is_some() {
            Some(EndFunctionKeyword::Return)
        } else if self.cst().match_token(first, Token::ReturnF).is_some() {
            Some(EndFunctionKeyword::ReturnF)
        } else if self.cst().match_token(first, Token::ReturnForm).is_some() {
            Some(EndFunctionKeyword::ReturnForm)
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
            .is_some_and(|n| self.cst().match_token(n, Token::DebugCommentMarker).is_some())
    }

    /// The marked line's own node.
    pub fn line(&self) -> Option<Definition<'t>> {
        non_trivia_children(self.cst(), self.syntax()).find_map(|n| Definition::cast(n, self.cst()))
    }
}
