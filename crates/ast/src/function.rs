use lelwel_erabasic_ym::lexer::Token;
use lelwel_erabasic_ym::parser::{Cst, Node, NodeRef, Rule};

use crate::expression::{ArgumentRef, Expression};
use crate::node::{AstNode, ErrorNode, ast_node, non_trivia_children};
use crate::pre_processor::PreProcessor;

ast_node!(Function, Rule::Function);
ast_node!(FunctionBody, Rule::FunctionBody);
ast_node!(InnerDefinition, Rule::InnerDefinition);
ast_node!(ReturnStatement, Rule::ReturnStatement);
ast_node!(LineTermination, Rule::LineTermination);

impl<'t> Function<'t> {
    pub fn name(&self) -> Option<&'t str> {
        self.cst()
            .match_token(
                non_trivia_children(self.cst(), self.syntax()).nth(1)?,
                Token::Identifier,
            )
            .map(|(text, _)| text)
    }

    /// The function's declared arguments (`arguments`/`argument_type` are
    /// elided in the grammar, so entries are just `Argument`/`ArgumentString`
    /// tokens directly among `function`'s children, each optionally followed
    /// by `= <default expression>`).
    pub fn arguments(&self) -> impl Iterator<Item = Argument<'t>> + 't {
        let cst = self.cst();
        let children: Vec<NodeRef> = non_trivia_children(cst, self.syntax()).collect();
        children
            .clone()
            .into_iter()
            .enumerate()
            .filter_map(move |(i, node)| {
                let arg = ArgumentRef::cast(node, cst)?;
                let default = match children.get(i + 1).map(|n| cst.get(*n)) {
                    Some(Node::Token(Token::Eq, _)) => {
                        children.get(i + 2).and_then(|n| Expression::cast(*n, cst))
                    }
                    _ => None,
                };
                Some(Argument {
                    token: arg,
                    default,
                })
            })
    }

    pub fn body(&self) -> Option<FunctionBody<'t>> {
        self.child()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Argument<'t> {
    token: ArgumentRef<'t>,
    default: Option<Expression<'t>>,
}

impl<'t> Argument<'t> {
    pub fn is_string(&self) -> bool {
        self.token.is_string()
    }

    pub fn text(&self) -> &'t str {
        self.token.text()
    }

    pub fn default(&self) -> Option<Expression<'t>> {
        self.default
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
    LineTermination(LineTermination<'t>),
}

impl<'t> InnerDefinitionKind<'t> {
    fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
        PreProcessor::cast(node, cst)
            .map(Self::PreProcessor)
            .or_else(|| ReturnStatement::cast(node, cst).map(Self::ReturnStatement))
            .or_else(|| LineTermination::cast(node, cst).map(Self::LineTermination))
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

    pub fn expression(&self) -> Option<Expression<'t>> {
        non_trivia_children(self.cst(), self.syntax()).find_map(|n| Expression::cast(n, self.cst()))
    }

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
