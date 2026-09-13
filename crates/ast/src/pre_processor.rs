use lelwel_erabasic_ym::lexer::Token;
use lelwel_erabasic_ym::parser::{Cst, NodeRef, Rule};

use crate::expression::Expression;
use crate::function::LineTermination;
use crate::node::{AstNode, ast_node, non_trivia_children};

ast_node!(PreProcessor, Rule::PreProcessor);
ast_node!(DimNumeric, Rule::DimNumeric);
ast_node!(DimString, Rule::DimString);
// The un-renamed alternative of `pre_processor_attribute`: an event
// modifier line such as `#PRI`, `#FUNCTION`, `#LOCALSIZE 10`, etc.
ast_node!(EventModifierLine, Rule::PreProcessorAttribute);
ast_node!(PreProcessorArguments, Rule::PreProcessorArguments);
ast_node!(StorageSpecifier, Rule::StorageSpecifier);
ast_node!(PreProcessorSpecialComment, Rule::PreProcessorSpecialComment);

/// A `pre_processor_block` whose branch is `meta_if_def (...) MetaEndIf`.
///
/// `pre_processor_block` also has a `MetaSkipStart definition* MetaSkipEnd`
/// branch, but that one isn't modeled yet, so `cast` rejects it and callers
/// see an unrecognized `PreProcessor` instead of a `Block`.
#[derive(Debug, Clone, Copy)]
pub struct PreProcessorBlock<'t> {
    node: NodeRef,
    cst: &'t Cst<'t>,
}

impl<'t> AstNode<'t> for PreProcessorBlock<'t> {
    fn can_cast(rule: Rule) -> bool {
        rule == Rule::PreProcessorBlock
    }

    fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
        if !cst.match_rule(node, Rule::PreProcessorBlock) {
            return None;
        }
        non_trivia_children(cst, node)
            .find_map(|n| MetaIfDef::cast(n, cst))
            .map(|_| Self { node, cst })
    }

    fn syntax(&self) -> NodeRef {
        self.node
    }

    fn cst(&self) -> &'t Cst<'t> {
        self.cst
    }
}

ast_node!(MetaIfDef, Rule::MetaIfDef);

impl<'t> PreProcessor<'t> {
    pub fn kind(&self) -> Option<PreProcessorKind<'t>> {
        non_trivia_children(self.cst(), self.syntax()).find_map(|n| PreProcessorKind::cast(n, self.cst()))
    }
}

#[derive(Debug, Clone, Copy)]
pub enum PreProcessorKind<'t> {
    DimNumeric(DimNumeric<'t>),
    DimString(DimString<'t>),
    EventModifier(EventModifierLine<'t>),
    Block(PreProcessorBlock<'t>),
    SpecialComment(PreProcessorSpecialComment<'t>),
}

impl<'t> PreProcessorKind<'t> {
    fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self> {
        DimNumeric::cast(node, cst)
            .map(Self::DimNumeric)
            .or_else(|| DimString::cast(node, cst).map(Self::DimString))
            .or_else(|| EventModifierLine::cast(node, cst).map(Self::EventModifier))
            .or_else(|| PreProcessorBlock::cast(node, cst).map(Self::Block))
            .or_else(|| PreProcessorSpecialComment::cast(node, cst).map(Self::SpecialComment))
    }
}

impl<'t> DimNumeric<'t> {
    pub fn storage_specifiers(&self) -> impl Iterator<Item = StorageSpecifier<'t>> + 't {
        let cst = self.cst();
        non_trivia_children(cst, self.syntax()).filter_map(move |n| StorageSpecifier::cast(n, cst))
    }

    pub fn name(&self) -> Option<PreProcessorArguments<'t>> {
        non_trivia_children(self.cst(), self.syntax()).find_map(|n| PreProcessorArguments::cast(n, self.cst()))
    }

    pub fn initializer(&self) -> Option<Expression<'t>> {
        non_trivia_children(self.cst(), self.syntax()).find_map(|n| Expression::cast(n, self.cst()))
    }

    pub fn line_termination(&self) -> Option<LineTermination<'t>> {
        non_trivia_children(self.cst(), self.syntax()).find_map(|n| LineTermination::cast(n, self.cst()))
    }
}

impl<'t> DimString<'t> {
    pub fn storage_specifiers(&self) -> impl Iterator<Item = StorageSpecifier<'t>> + 't {
        let cst = self.cst();
        non_trivia_children(cst, self.syntax()).filter_map(move |n| StorageSpecifier::cast(n, cst))
    }

    pub fn name(&self) -> Option<PreProcessorArguments<'t>> {
        non_trivia_children(self.cst(), self.syntax()).find_map(|n| PreProcessorArguments::cast(n, self.cst()))
    }

    pub fn initializer(&self) -> Option<Expression<'t>> {
        non_trivia_children(self.cst(), self.syntax()).find_map(|n| Expression::cast(n, self.cst()))
    }

    pub fn line_termination(&self) -> Option<LineTermination<'t>> {
        non_trivia_children(self.cst(), self.syntax()).find_map(|n| LineTermination::cast(n, self.cst()))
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
        non_trivia_children(self.cst(), self.syntax()).find_map(|n| PreProcessorArguments::cast(n, self.cst()))
    }
}

impl<'t> PreProcessorBlock<'t> {
    /// The `definition`s nested inside this `[IF ...]` block, ignoring the
    /// `[IF ...]`/`[ELSEIF ...]`/`[ELSE]`/`[ENDIF]` markers themselves.
    /// Branch structure isn't modeled yet since the grammar doesn't
    /// distinguish branches beyond the marker tokens.
    pub fn definitions(&self) -> impl Iterator<Item = crate::file::Definition<'t>> + 't {
        let cst = self.cst();
        non_trivia_children(cst, self.syntax()).filter_map(move |n| crate::file::Definition::cast(n, cst))
    }
}

impl<'t> PreProcessorSpecialComment<'t> {
    pub fn is_debug(&self) -> bool {
        self.text().trim() == ";#;"
    }
}
