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

use lelwel_erabasic_ym::parser::{Cst, Node, NodeRef, Rule, Span};
use ptree::{PrintConfig, TreeBuilder};

use crate::{
    AstNode, Definition, Expression, File, FunctionBody, InnerDefinitionKind, EmptyLine, LineTermination,
    PreProcessor,
};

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
    let file = File::cast(NodeRef::ROOT, cst).expect("root node is always `file`");
    let mut w = Walker {
        tree: TreeBuilder::new(format!("File [{:?}]", file.span())),
        visited: HashSet::new(),
    };
    w.visit(file.syntax());
    for def in file.definitions() {
        w.definition(&def);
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
    fn visit(&mut self, node: NodeRef) {
        self.visited.insert(node);
    }

    fn definition(&mut self, def: &Definition<'_>) {
        self.visit(def.syntax());
        match def {
            Definition::PreProcessor(pp) => self.pre_processor(pp),
            Definition::Function(f) => self.function(f),
            Definition::Expression(e) => self.expression(e),
            Definition::EmptyLine(el) => self.empty_line(el),
            Definition::MarkedLine(m) => {
                self.tree.begin_child(format!(
                    "MarkedLine debug={:?} [{:?}]",
                    m.is_debug(),
                    m.span()
                ));
                if let Some(line) = m.line() {
                    self.definition(&line);
                }
                self.tree.end_child();
            }
            Definition::Error(e) => {
                self.tree
                    .add_empty_child(format!("Error {:?} [{:?}]", e.text(), e.span()));
            }
        }
    }

    fn empty_line(&mut self, el: &EmptyLine<'_>) {
        self.visit(el.syntax());
        self.tree
            .begin_child(format!("EmptyLine [{:?}]", el.span()));
        if let Some(lt) = el.line_termination() {
            self.line_termination(&lt);
        }
        self.tree.end_child();
    }

    fn line_termination(&mut self, lt: &LineTermination<'_>) {
        self.visit(lt.syntax());
        self.tree
            .add_empty_child(format!("LineTermination [{:?}]", lt.span()));
    }

    fn pre_processor(&mut self, pp: &PreProcessor<'_>) {
        self.visit(pp.syntax());
        match pp {
            PreProcessor::DimDeclaration(d) => {
                let name = d.name();
                if let Some(n) = &name {
                    self.visit(n.syntax());
                }
                self.tree.begin_child(format!(
                    "DimDeclaration {:?} [{:?}]",
                    name.and_then(|n| n.identifier()),
                    d.span()
                ));
                if let Some(inits) = d.initializers() {
                    self.visit(inits.syntax());
                    for init in inits.expressions() {
                        self.expression(&init);
                    }
                }
                if let Some(lt) = d.line_termination() {
                    self.line_termination(&lt);
                }
                self.tree.end_child();
            }
            PreProcessor::EventModifier(m) => {
                if let Some(a) = m.argument() {
                    self.visit(a.syntax());
                }
                self.tree.add_empty_child(format!(
                    "EventModifier {:?} [{:?}]",
                    m.modifier(),
                    m.span()
                ));
            }
            PreProcessor::LocalSize(l) => {
                self.tree.begin_child(format!(
                    "LocalSize {:?} [{:?}]",
                    l.keyword(),
                    l.span()
                ));
                if let Some(size) = l.size() {
                    self.expression(&size);
                }
                self.tree.end_child();
            }
            PreProcessor::Define(d) => {
                let name = d.name();
                if let Some(n) = &name {
                    self.visit(n.syntax());
                }
                self.tree.begin_child(format!(
                    "Define {:?} [{:?}]",
                    name.and_then(|n| n.identifier()),
                    d.span()
                ));
                if let Some(value) = d.value() {
                    self.expression(&value);
                }
                self.tree.end_child();
            }
        }
    }

    fn function(&mut self, f: &crate::Function<'_>) {
        self.visit(f.syntax());
        self.tree
            .begin_child(format!("Function {:?} [{:?}]", f.name(), f.span()));
        for arg in f.arguments() {
            self.visit(arg.syntax());
            let variable = arg.variable();
            if let Some(v) = &variable {
                self.visit(v.syntax());
            }
            let default = arg.default();
            self.tree
                .begin_child(format!("Argument {:?}", variable.map_or("", |v| v.text())));
            if let Some(e) = default {
                self.expression(&e);
            }
            self.tree.end_child();
        }
        if let Some(body) = f.body() {
            self.function_body(&body);
        }
        self.tree.end_child();
    }

    fn function_body(&mut self, body: &FunctionBody<'_>) {
        self.visit(body.syntax());
        self.tree
            .begin_child(format!("FunctionBody [{:?}]", body.span()));
        for inner in body.inner_definitions() {
            self.visit(inner.syntax());
            match inner.kind() {
                Some(InnerDefinitionKind::PreProcessor(pp)) => self.pre_processor(&pp),
                Some(InnerDefinitionKind::ReturnStatement(ret)) => {
                    self.visit(ret.syntax());
                    self.tree.begin_child(format!(
                        "ReturnStatement {:?} [{:?}]",
                        ret.keyword(),
                        ret.span()
                    ));
                    if let Some(values) = ret.values() {
                        self.visit(values.syntax());
                        for e in values.expressions() {
                            self.expression(&e);
                        }
                    }
                    if let Some(lt) = ret.line_termination() {
                        self.line_termination(&lt);
                    }
                    self.tree.end_child();
                }
                Some(InnerDefinitionKind::EmptyLine(el)) => self.empty_line(&el),
                None => {
                    self.tree.add_empty_child(format!(
                        "InnerDefinition(unrecognized) [{:?}]",
                        inner.span()
                    ));
                }
            }
        }
        for err in body.errors() {
            self.visit(err.syntax());
            self.tree
                .add_empty_child(format!("Error {:?} [{:?}]", err.text(), err.span()));
        }
        self.tree.end_child();
    }

    fn expression(&mut self, e: &Expression<'_>) {
        self.visit(e.syntax());
        match e {
            Expression::Binary(b) => {
                self.tree.begin_child(format!(
                    "Binary {:?} [{:?}]",
                    b.operator().map(|o| o.text()),
                    b.span()
                ));
                if let Some(lhs) = b.lhs() {
                    self.expression(&lhs);
                }
                if let Some(rhs) = b.rhs() {
                    self.expression(&rhs);
                }
                self.tree.end_child();
            }
            Expression::Unary(u) => {
                self.tree.begin_child(format!(
                    "Unary {:?} [{:?}]",
                    u.operator().map(|o| o.text()),
                    u.span()
                ));
                if let Some(operand) = u.operand() {
                    self.expression(&operand);
                }
                self.tree.end_child();
            }
            Expression::Ternary(t) => {
                self.tree.begin_child(format!("Ternary [{:?}]", t.span()));
                if let Some(cond) = t.condition() {
                    self.expression(&cond);
                }
                if let Some(then) = t.then_branch() {
                    self.expression(&then);
                }
                if let Some(else_) = t.else_branch() {
                    self.expression(&else_);
                }
                self.tree.end_child();
            }
            Expression::Parenthesis(p) => {
                self.tree
                    .begin_child(format!("Parenthesis [{:?}]", p.span()));
                if let Some(inner) = p.inner() {
                    self.expression(&inner);
                }
                self.tree.end_child();
            }
            Expression::StringLiteral(s) => {
                self.tree.add_empty_child(format!(
                    "StringLiteral {:?} [{:?}]",
                    s.value(),
                    s.span()
                ));
            }
            Expression::NumericLiteral(n) => {
                self.tree.add_empty_child(format!(
                    "NumericLiteral {:?} [{:?}]",
                    n.text(),
                    n.span()
                ));
            }
        }
    }
}
