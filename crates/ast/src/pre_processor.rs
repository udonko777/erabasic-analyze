use syntax::lexer::Token;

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
    /// `#DIM` or `#DIMS`.
    ///
    /// The parser lexes both as a single `HashDim` token, so this is the
    /// only way to tell them apart.
    pub fn kind(&self) -> Option<DimKind> {
        non_trivia_children(self.cst(), self.syntax())
            .find_map(|n| self.cst().match_token(n, Token::HashDim))
            .and_then(|(text, _)| DimKind::from_text(text))
    }

    /// `true` for `#DIMS` (string variable), `false` for `#DIM` (integer variable).
    pub fn is_string(&self) -> bool {
        self.kind() == Some(DimKind::Dims)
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
    /// The event-modifier keyword (e.g. `#PRI`, `#FUNCTION`).
    pub fn modifier(&self) -> Option<EventModifier> {
        keyword(self).and_then(EventModifier::from_text)
    }
}

impl<'t> LocalSizeAttribute<'t> {
    /// `#LOCALSIZE` or `#LOCALSSIZE`.
    pub fn kind(&self) -> Option<LocalSizeKind> {
        keyword(self).and_then(LocalSizeKind::from_text)
    }
}

/// The keyword of a `#DIM` declaration (the `HashDim` token).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DimKind {
    /// `#DIM`, an integer variable.
    Dim,
    /// `#DIMS`, a string variable.
    Dims,
}

impl DimKind {
    /// Must stay in sync with the `HashDim` regex in `syntax::lexer::token`.
    fn from_text(text: &str) -> Option<Self> {
        Some(match text {
            "#DIM" => Self::Dim,
            "#DIMS" => Self::Dims,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dim => "#DIM",
            Self::Dims => "#DIMS",
        }
    }
}

/// The keyword of an event-modifier attribute (the `HashEventModifier` token).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventModifier {
    /// `#SINGLE`
    Single,
    /// `#PRI`
    Pri,
    /// `#LATER`
    Later,
    /// `#ONLY`
    Only,
    /// `#FUNCTION`
    Function,
    /// `#FUNCTIONS`
    Functions,
}

impl EventModifier {
    /// Must stay in sync with the `HashEventModifier` regex in
    /// `syntax::lexer::token`.
    fn from_text(text: &str) -> Option<Self> {
        Some(match text {
            "#SINGLE" => Self::Single,
            "#PRI" => Self::Pri,
            "#LATER" => Self::Later,
            "#ONLY" => Self::Only,
            "#FUNCTION" => Self::Function,
            "#FUNCTIONS" => Self::Functions,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Single => "#SINGLE",
            Self::Pri => "#PRI",
            Self::Later => "#LATER",
            Self::Only => "#ONLY",
            Self::Function => "#FUNCTION",
            Self::Functions => "#FUNCTIONS",
        }
    }
}

/// The keyword of a local-size attribute (the `HashLocalSize` token).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LocalSizeKind {
    /// `#LOCALSIZE`, the size of `LOCAL`.
    LocalSize,
    /// `#LOCALSSIZE`, the size of `LOCALS`.
    LocalSSize,
}

impl LocalSizeKind {
    /// Must stay in sync with the `HashLocalSize` regex in
    /// `syntax::lexer::token`.
    fn from_text(text: &str) -> Option<Self> {
        Some(match text {
            "#LOCALSIZE" => Self::LocalSize,
            "#LOCALSSIZE" => Self::LocalSSize,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::LocalSize => "#LOCALSIZE",
            Self::LocalSSize => "#LOCALSSIZE",
        }
    }
}
