use lelwel_erabasic_ym::lexer::Token;
use lelwel_erabasic_ym::parser::{Cst, NodeRef, Rule};

use crate::expression::Expression;
use crate::function::LineTermination;
use crate::node::{AstNode, ast_node, non_trivia_children};

ast_node!(PreProcessor, Rule::PreProcessor);
ast_node!(DimDeclaration, Rule::DimDeclaration);
// The un-renamed alternative of `pre_processor_attribute`: an event
// modifier line such as `#PRI`, `#FUNCTION`, `#LOCALSIZE 10`, etc.
ast_node!(EventModifierLine, Rule::PreProcessorAttribute);
ast_node!(PreProcessorArguments, Rule::PreProcessorArguments);
ast_node!(StorageSpecifier, Rule::StorageSpecifier);
ast_node!(PreProcessorSpecialComment, Rule::PreProcessorSpecialComment);

impl<'t> PreProcessor<'t> {
    pub fn kind(&self) -> Option<PreProcessorKind<'t>> {
        non_trivia_children(self.cst(), self.syntax())
            .find_map(|n| PreProcessorKind::cast(n, self.cst()))
    }
}

#[derive(Debug, Clone, Copy)]
pub enum PreProcessorKind<'t> {
    DimDeclaration(DimDeclaration<'t>),
    EventModifier(EventModifierLine<'t>),
    SpecialComment(PreProcessorSpecialComment<'t>),
}

impl<'t> PreProcessorKind<'t> {
    fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
        DimDeclaration::cast(node, cst)
            .map(Self::DimDeclaration)
            .or_else(|| EventModifierLine::cast(node, cst).map(Self::EventModifier))
            .or_else(|| PreProcessorSpecialComment::cast(node, cst).map(Self::SpecialComment))
    }
}

impl<'t> DimDeclaration<'t> {
    /// The declaration keyword text, either `"#DIM"` or `"#DIMS"`.
    ///
    /// The parser lexes both as a single `HashDIM` token, so this is the
    /// only way to tell them apart.
    pub fn keyword(&self) -> Option<&'t str> {
        non_trivia_children(self.cst(), self.syntax())
            .find_map(|n| self.cst().match_token(n, Token::HashDIM))
            .map(|(text, _)| text)
    }

    /// `true` for `#DIMS` (string variable), `false` for `#DIM` (integer variable).
    pub fn is_string(&self) -> bool {
        self.keyword() == Some("#DIMS")
    }

    pub fn storage_specifiers(&self) -> impl Iterator<Item = StorageSpecifier<'t>> + 't {
        self.children()
    }

    pub fn name(&self) -> Option<PreProcessorArguments<'t>> {
        self.child()
    }

    pub fn initializer(&self) -> Option<Expression<'t>> {
        non_trivia_children(self.cst(), self.syntax()).find_map(|n| Expression::cast(n, self.cst()))
    }

    pub fn line_termination(&self) -> Option<LineTermination<'t>> {
        self.child()
    }
}

impl<'t> PreProcessorArguments<'t> {
    pub fn identifier(&self) -> Option<&'t str> {
        non_trivia_children(self.cst(), self.syntax())
            .find_map(|n| self.cst().match_token(n, Token::Identifier))
            .map(|(text, _)| text)
    }
}

impl<'t> EventModifierLine<'t> {
    /// The event-modifier keyword text (e.g. `"#PRI"`, `"#FUNCTION"`).
    ///
    /// `event_modifiers` is elided, so the keyword token is a direct child
    /// rather than being wrapped in its own node.
    pub fn modifier(&self) -> Option<&'t str> {
        non_trivia_children(self.cst(), self.syntax()).find_map(|n| {
            if PreProcessorArguments::cast(n, self.cst()).is_some()
                || LineTermination::cast(n, self.cst()).is_some()
            {
                None
            } else {
                Some(self.cst().source()[self.cst().span(n)].trim())
            }
        })
    }

    pub fn argument(&self) -> Option<PreProcessorArguments<'t>> {
        self.child()
    }
}

impl<'t> PreProcessorSpecialComment<'t> {
    pub fn is_debug(&self) -> bool {
        self.text().trim() == ";#;"
    }
}
