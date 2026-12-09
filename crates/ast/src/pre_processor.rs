use lelwel_erabasic_ym::lexer::Token;

use crate::generated::{
    DimDeclaration, EventModifierAttribute, LocalSizeAttribute, PreProcessorArguments,
};
use crate::node::{AstNode, non_trivia_children};

/// The text of the first non-trivia child, i.e. the leading keyword token.
fn keyword<'t, N: AstNode<'t>>(node: &N) -> Option<&'t str> {
    let first = non_trivia_children(node.cst(), node.syntax()).next()?;
    Some(node.cst().source()[node.cst().span(first)].trim())
}

impl<'t> DimDeclaration<'t> {
    /// The declaration keyword text, either `"#DIM"` or `"#DIMS"`.
    ///
    /// The parser lexes both as a single `HashDim` token, so this is the
    /// only way to tell them apart.
    pub fn keyword(&self) -> Option<&'t str> {
        non_trivia_children(self.cst(), self.syntax())
            .find_map(|n| self.cst().match_token(n, Token::HashDim))
            .map(|(text, _)| text)
    }

    /// `true` for `#DIMS` (string variable), `false` for `#DIM` (integer variable).
    pub fn is_string(&self) -> bool {
        self.keyword() == Some("#DIMS")
    }

    /// The storage specifier texts (`"SAVEDATA"`, `"REF"`, ...), in order.
    ///
    /// The parser lexes all of them as a single `StorageSpecifier` token.
    pub fn storage_specifiers(&self) -> impl Iterator<Item = &'t str> + 't {
        let cst = self.cst();
        non_trivia_children(cst, self.syntax())
            .filter_map(move |n| cst.match_token(n, Token::StorageSpecifier))
            .map(|(text, _)| text)
    }
}

impl<'t> PreProcessorArguments<'t> {
    pub fn identifier(&self) -> Option<&'t str> {
        non_trivia_children(self.cst(), self.syntax())
            .find_map(|n| self.cst().match_token(n, Token::Identifier))
            .map(|(text, _)| text)
    }
}

impl<'t> EventModifierAttribute<'t> {
    /// The event-modifier keyword text (e.g. `"#PRI"`, `"#FUNCTION"`).
    pub fn modifier(&self) -> Option<&'t str> {
        keyword(self)
    }
}

impl<'t> LocalSizeAttribute<'t> {
    /// `"#LOCALSIZE"` or `"#LOCALSSIZE"`.
    pub fn keyword(&self) -> Option<&'t str> {
        keyword(self)
    }
}
