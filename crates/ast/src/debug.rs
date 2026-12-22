//! A debug rendering of the typed AST, plus a coverage report of the CST
//! rule nodes the AST never reached.
//!
//! The walker visits every typed node through the public accessors and
//! records each node's `syntax()`. Any CST rule node that was not recorded
//! is content the AST silently drops, so it is listed under `uncovered`.
//! Shared by `dump --tree ast`, the fixture snapshot tests and the corpus
//! report, so all three see the same notion of coverage.

use std::collections::HashSet;
use std::fmt;

use ptree::{PrintConfig, TreeBuilder};
use syntax::parser::{Cst, Node, NodeRef, Rule, Span};

use crate::node::is_trivia_rule;
use crate::{AnyNode, AstNode, DimKind, EventModifier, File, LocalSizeKind};

/// A CST rule node that the AST did not reach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uncovered {
    pub rule: Rule,
    pub span: Span,
}

/// The rendered AST tree and the CST rule nodes it did not reach.
pub struct Rendered<'t> {
    cst: &'t Cst<'t>,
    pub tree: String,
    /// Only the topmost unreached node of each unreached subtree, in
    /// document order.
    pub uncovered: Vec<Uncovered>,
}

impl fmt::Display for Rendered<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.tree)?;
        if !self.uncovered.is_empty() {
            writeln!(f, "\n--- uncovered ---")?;
            for u in &self.uncovered {
                writeln!(
                    f,
                    "{:?} {:?} [{:?}]",
                    u.rule,
                    first_line(&self.cst.source()[u.span.clone()]),
                    u.span
                )?;
            }
        }
        Ok(())
    }
}

/// The first line of `text` (keeping its line break), with an ellipsis if
/// more lines follow.
fn first_line(text: &str) -> String {
    match text.split_once('\n') {
        Some((first, rest)) if !rest.is_empty() => format!("{first}\n…"),
        _ => text.to_owned(),
    }
}

/// Rules without an AST type of their own: they count as reached when
/// their parent is, and their children are checked as usual.
const TRANSPARENT: &[Rule] = &[];

pub fn render<'t>(cst: &'t Cst<'t>) -> Rendered<'t> {
    let file = AnyNode::from(File::root(cst));
    let mut w = Walker {
        tree: TreeBuilder::new(label(&file)),
        visited: HashSet::from([file.syntax()]),
    };
    for child in file.child_nodes() {
        w.node(child);
    }

    let mut out = Vec::new();
    // `PrintConfig::default()` rather than `from_env()`, so the output never
    // depends on the user's ptree configuration.
    ptree::write_tree_with(&w.tree.build(), &mut out, &PrintConfig::default())
        .expect("writing to a Vec never fails");

    let mut uncovered = Vec::new();
    collect_uncovered(cst, NodeRef::ROOT, &w.visited, &mut uncovered);

    Rendered {
        cst,
        tree: String::from_utf8(out).expect("ptree writes UTF-8"),
        uncovered,
    }
}

fn collect_uncovered(
    cst: &Cst<'_>,
    node: NodeRef,
    visited: &HashSet<NodeRef>,
    out: &mut Vec<Uncovered>,
) {
    for child in cst.children(node) {
        let Node::Rule(rule, _) = cst.get(child) else {
            continue;
        };
        if is_trivia_rule(rule) {
            continue;
        }
        if visited.contains(&child) || TRANSPARENT.contains(&rule) {
            collect_uncovered(cst, child, visited, out);
        } else {
            out.push(Uncovered {
                rule,
                span: cst.span(child),
            });
        }
    }
}

struct Walker {
    tree: TreeBuilder,
    visited: HashSet<NodeRef>,
}

impl Walker {
    /// Records `node` as reached and adds it, with its AST children, to the
    /// tree. The children come from the generated `child_nodes`, which goes
    /// through the public accessors, so anything they miss stays uncovered.
    fn node(&mut self, node: AnyNode<'_>) {
        self.visited.insert(node.syntax());
        self.tree.begin_child(label(&node));
        for child in node.child_nodes() {
            self.node(child);
        }
        self.tree.end_child();
    }
}

/// `Kind detail [span]`, or `Kind [span]` for nodes without details.
fn label(node: &AnyNode<'_>) -> String {
    match detail(node) {
        Some(d) => format!("{} {d} [{:?}]", node.kind_name(), node.span()),
        None => format!("{} [{:?}]", node.kind_name(), node.span()),
    }
}

/// What a node carries besides its AST children: names, keywords,
/// operators and literal texts, i.e. the token accessors.
fn detail(node: &AnyNode<'_>) -> Option<String> {
    let d = match node {
        AnyNode::DimDeclaration(d) => format!("{:?}", d.kind().map(DimKind::as_str)),
        AnyNode::EventModifierAttribute(m) => {
            format!("{:?}", m.modifier().map(EventModifier::as_str))
        }
        AnyNode::LocalSizeAttribute(l) => format!("{:?}", l.kind().map(LocalSizeKind::as_str)),
        AnyNode::PreProcessorArguments(a) => format!("{:?}", a.identifier()),
        AnyNode::ReturnStatement(r) => format!("{:?}", r.keyword()),
        AnyNode::AssignmentTailSimple(a) => format!("{:?}", a.rhs()),
        AnyNode::AssignmentTailCompound(a) => format!("{:?}", a.op_kind()),
        AnyNode::AssignmentTailIncrement(a) => format!("{:?}", a.op_kind()),
        AnyNode::CommandOthers(c) => format!("{:?}", c.name()),
        AnyNode::MarkedLine(m) => format!("debug={:?}", m.is_debug()),
        AnyNode::BinaryExpr(b) => format!(
            "{:?}",
            b.op_token().map(|t| &b.cst().source()[b.cst().span(t)])
        ),
        AnyNode::UnaryExpr(u) => format!(
            "{:?}",
            u.op_token().map(|t| &u.cst().source()[u.cst().span(t)])
        ),
        AnyNode::PostfixExpr(p) => format!(
            "{:?}",
            p.op_token().map(|t| &p.cst().source()[p.cst().span(t)])
        ),
        AnyNode::CaseClauseIs(c) => format!(
            "{:?}",
            c.op_token().map(|t| &c.cst().source()[c.cst().span(t)])
        ),
        AnyNode::StringLiteral(s) => format!("{:?}", s.value()),
        AnyNode::Name(_)
        | AnyNode::NameRef(_)
        | AnyNode::NumericLiteral(_)
        | AnyNode::VariableAccess(_)
        | AnyNode::FunctionCall(_)
        | AnyNode::FormString(_)
        | AnyNode::YenAtTernary(_)
        | AnyNode::RenameRef(_)
        | AnyNode::ErrorNode(_) => format!("{:?}", node.text()),
        _ => return None,
    };
    Some(d)
}
