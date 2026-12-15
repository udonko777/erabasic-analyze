use syntax::lexer::Token;

use crate::generated::{Name, NameRef};
use crate::node::{AstNode, non_trivia_children};

impl<'t> Name<'t> {
    /// The identifier text, or `None` when it is missing.
    ///
    /// The grammar requires a name after `@` and `$`, so on a line such as
    /// a bare `@` the parser still opens a `name` node, reports the missing
    /// identifier and leaves the node empty. Use this, not
    /// [`AstNode::text`], to tell the two apart.
    pub fn identifier(&self) -> Option<&'t str> {
        identifier(self)
    }
}

impl<'t> NameRef<'t> {
    /// The identifier text, or `None` when it is missing (see
    /// [`Name::identifier`]).
    pub fn identifier(&self) -> Option<&'t str> {
        identifier(self)
    }
}

fn identifier<'t>(node: &impl AstNode<'t>) -> Option<&'t str> {
    let cst = node.cst();
    non_trivia_children(cst, node.syntax())
        .find_map(|n| cst.match_token(n, Token::Identifier))
        .map(|(text, _)| text)
}
