use lelwel_erabasic_ym::parser::{Cst, NodeRef, Rule};

use crate::expression::Expression;
use crate::function::{EmptyLine, Function, MarkedLine};
use crate::node::{AstNode, ErrorNode, ast_node, non_trivia_children};
use crate::pre_processor::PreProcessor;

ast_node!(File, Rule::File);

impl<'t> File<'t> {
    /// `definition` is elided in the grammar, so `file`'s children are
    /// directly the matched alternative nodes. Note that the
    /// `expression line_termination` alternative is *two* siblings here
    /// (unlike `function`/`pre_processor`, which own their trailing
    /// `line_termination` as a nested child) — that asymmetry comes
    /// straight from the grammar, so it's preserved rather than hidden.
    pub fn definitions(&self) -> impl Iterator<Item = Definition<'t>> + 't {
        let cst = self.cst();
        non_trivia_children(cst, self.syntax()).filter_map(move |n| Definition::cast(n, cst))
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Definition<'t> {
    PreProcessor(PreProcessor<'t>),
    Function(Function<'t>),
    Expression(Expression<'t>),
    EmptyLine(EmptyLine<'t>),
    MarkedLine(MarkedLine<'t>),
    /// Content the parser couldn't match against any rule (e.g. a statement
    /// like `PRINTL ...`, since no statement grammar exists yet).
    Error(ErrorNode<'t>),
}

impl<'t> Definition<'t> {
    pub fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
        PreProcessor::cast(node, cst)
            .map(Self::PreProcessor)
            .or_else(|| Function::cast(node, cst).map(Self::Function))
            .or_else(|| EmptyLine::cast(node, cst).map(Self::EmptyLine))
            .or_else(|| MarkedLine::cast(node, cst).map(Self::MarkedLine))
            .or_else(|| Expression::cast(node, cst).map(Self::Expression))
            .or_else(|| ErrorNode::cast(node, cst).map(Self::Error))
    }

    pub fn syntax(&self) -> NodeRef {
        match self {
            Self::PreProcessor(n) => n.syntax(),
            Self::Function(n) => n.syntax(),
            Self::Expression(n) => n.syntax(),
            Self::EmptyLine(n) => n.syntax(),
            Self::MarkedLine(n) => n.syntax(),
            Self::Error(n) => n.syntax(),
        }
    }

    pub fn cst(&self) -> &'t Cst<'t> {
        match self {
            Self::PreProcessor(n) => n.cst(),
            Self::Function(n) => n.cst(),
            Self::Expression(n) => n.cst(),
            Self::EmptyLine(n) => n.cst(),
            Self::MarkedLine(n) => n.cst(),
            Self::Error(n) => n.cst(),
        }
    }
}
