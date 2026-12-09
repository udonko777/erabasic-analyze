use lelwel_erabasic_ym::parser::{Cst, NodeRef};

use crate::generated::File;
use crate::node::AstNode;

impl<'t> File<'t> {
    /// The typed root of `cst`.
    pub fn root(cst: &'t Cst<'t>) -> Self {
        Self::cast(NodeRef::ROOT, cst).expect("root node is always `file`")
    }
}
