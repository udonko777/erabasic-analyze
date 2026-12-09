use lelwel_erabasic_ym::parser::{Cst, NodeRef};

use crate::generated::{Definition, File};
use crate::node::AstNode;

impl<'t> File<'t> {
    /// The typed root of `cst`.
    pub fn root(cst: &'t Cst<'t>) -> Self {
        Self::cast(NodeRef::ROOT, cst).expect("root node is always `file`")
    }

    /// `definition` is elided in the grammar, so `file`'s children are
    /// directly the matched alternative nodes. Note that the
    /// `expression line_termination` alternative is *two* siblings here
    /// (unlike `function`/`pre_processor`, which own their trailing
    /// `line_termination` as a nested child) — that asymmetry comes
    /// straight from the grammar, so it's preserved rather than hidden.
    pub fn definitions(&self) -> impl Iterator<Item = Definition<'t>> + 't {
        self.children()
    }
}
