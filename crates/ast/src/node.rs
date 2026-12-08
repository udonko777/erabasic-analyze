use lelwel_erabasic_ym::lexer::Token;
use lelwel_erabasic_ym::parser::{Cst, Node, NodeRef, Rule, Span};

/// A typed wrapper around a single lelwel CST rule node.
///
/// Every `cast` is fallible: the CST may contain `Rule::Error` nodes or
/// unexpected shapes wherever the grammar is still incomplete, so callers
/// get `None` instead of a panic and can keep walking the rest of the tree.
pub trait AstNode<'t>: Sized {
    fn can_cast(rule: Rule) -> bool;
    fn cast(node: NodeRef, cst: &'t Cst<'t>) -> Option<Self>;
    fn syntax(&self) -> NodeRef;
    fn cst(&self) -> &'t Cst<'t>;

    fn span(&self) -> Span {
        self.cst().span(self.syntax())
    }

    fn text(&self) -> &'t str {
        &self.cst().source()[self.span()]
    }

    /// The first child castable to `T`, in document order, skipping trivia.
    fn child<T: AstNode<'t>>(&self) -> Option<T> {
        non_trivia_children(self.cst(), self.syntax()).find_map(|n| T::cast(n, self.cst()))
    }

    /// All children castable to `T`, in document order, skipping trivia.
    fn children<T: AstNode<'t>>(&self) -> impl Iterator<Item = T> + 't {
        let cst = self.cst();
        non_trivia_children(cst, self.syntax()).filter_map(move |n| T::cast(n, cst))
    }
}

fn is_trivia_token(token: Token) -> bool {
    matches!(
        token,
        Token::Whitespace | Token::SkipRegion | Token::ConditionalDirective
    )
}

/// Direct children of `node`, with skipped trivia tokens filtered out.
pub(crate) fn non_trivia_children<'t>(
    cst: &'t Cst<'t>,
    node: NodeRef,
) -> impl Iterator<Item = NodeRef> + 't {
    cst.children(node)
        .filter(move |child| match cst.get(*child) {
            Node::Token(token, _) => !is_trivia_token(token),
            Node::Rule(..) => true,
        })
}
