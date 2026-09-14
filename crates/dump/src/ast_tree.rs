use ast::{AstNode, Definition, Expression, File, InnerDefinitionKind, PreProcessorKind};
use lelwel_erabasic_ym::parser::{Cst, NodeRef};

use ptree::TreeBuilder;

pub fn print(cst: &Cst<'_>) {
    let file = File::cast(NodeRef::ROOT, cst).expect("root node is always `file`");
    let mut tree = TreeBuilder::new(format!("File [{:?}]", file.span()));
    for def in file.definitions() {
        build_definition(&mut tree, &def);
    }
    ptree::print_tree(&tree.build()).unwrap();
}

fn build_definition(tree: &mut TreeBuilder, def: &Definition<'_>) {
    match def {
        Definition::PreProcessor(pp) => build_pre_processor(tree, pp),
        Definition::Function(f) => build_function(tree, f),
        Definition::Expression(e) => build_expression(tree, e),
        Definition::LineTermination(lt) => {
            tree.add_empty_child(format!("LineTermination [{:?}]", lt.span()));
        }
        Definition::Error(e) => {
            tree.add_empty_child(format!("Error {:?} [{:?}]", e.text(), e.span()));
        }
    }
}

fn build_pre_processor(tree: &mut TreeBuilder, pp: &ast::PreProcessor<'_>) {
    match pp.kind() {
        Some(PreProcessorKind::DimNumeric(d)) => {
            tree.begin_child(format!(
                "DimNumeric {:?} [{:?}]",
                d.name().and_then(|n| n.identifier()),
                d.span()
            ));
            if let Some(init) = d.initializer() {
                build_expression(tree, &init);
            }
            tree.end_child();
        }
        Some(PreProcessorKind::DimString(d)) => {
            tree.begin_child(format!(
                "DimString {:?} [{:?}]",
                d.name().and_then(|n| n.identifier()),
                d.span()
            ));
            if let Some(init) = d.initializer() {
                build_expression(tree, &init);
            }
            tree.end_child();
        }
        Some(PreProcessorKind::EventModifier(m)) => {
            tree.add_empty_child(format!("EventModifier {:?} [{:?}]", m.modifier(), m.span()));
        }
        Some(PreProcessorKind::Block(b)) => {
            tree.begin_child(format!("PreProcessorBlock [{:?}]", b.span()));
            for def in b.definitions() {
                build_definition(tree, &def);
            }
            tree.end_child();
        }
        Some(PreProcessorKind::SpecialComment(c)) => {
            tree.add_empty_child(format!("SpecialComment {:?} [{:?}]", c.text(), c.span()));
        }
        None => {
            tree.add_empty_child(format!("PreProcessor(unrecognized) [{:?}]", pp.span()));
        }
    }
}

fn build_function(tree: &mut TreeBuilder, f: &ast::Function<'_>) {
    tree.begin_child(format!("Function {:?} [{:?}]", f.name(), f.span()));
    for arg in f.arguments() {
        tree.add_empty_child(format!(
            "Argument {:?} default={:?}",
            arg.text(),
            arg.default().map(|e| e.text())
        ));
    }
    if let Some(body) = f.body() {
        build_function_body(tree, &body);
    }
    tree.end_child();
}

fn build_function_body(tree: &mut TreeBuilder, body: &ast::FunctionBody<'_>) {
    tree.begin_child(format!("FunctionBody [{:?}]", body.span()));
    for inner in body.inner_definitions() {
        match inner.kind() {
            Some(InnerDefinitionKind::PreProcessor(pp)) => build_pre_processor(tree, &pp),
            Some(InnerDefinitionKind::ReturnStatement(ret)) => {
                tree.begin_child(format!(
                    "ReturnStatement {:?} [{:?}]",
                    ret.keyword(),
                    ret.span()
                ));
                if let Some(e) = ret.expression() {
                    build_expression(tree, &e);
                }
                tree.end_child();
            }
            Some(InnerDefinitionKind::LineTermination(lt)) => {
                tree.add_empty_child(format!("LineTermination [{:?}]", lt.span()));
            }
            None => {
                tree.add_empty_child(format!(
                    "InnerDefinition(unrecognized) [{:?}]",
                    inner.span()
                ));
            }
        }
    }
    for err in body.errors() {
        tree.add_empty_child(format!("Error {:?} [{:?}]", err.text(), err.span()));
    }
    tree.end_child();
}

fn build_expression(tree: &mut TreeBuilder, e: &Expression<'_>) {
    match e {
        Expression::Binary(b) => {
            tree.begin_child(format!(
                "Binary {:?} [{:?}]",
                b.operator().map(|o| o.text()),
                b.span()
            ));
            if let Some(lhs) = b.lhs() {
                build_expression(tree, &lhs);
            }
            if let Some(rhs) = b.rhs() {
                build_expression(tree, &rhs);
            }
            tree.end_child();
        }
        Expression::Unary(u) => {
            tree.begin_child(format!(
                "Unary {:?} [{:?}]",
                u.operator().map(|o| o.text()),
                u.span()
            ));
            if let Some(operand) = u.operand() {
                build_expression(tree, &operand);
            }
            tree.end_child();
        }
        Expression::Ternary(t) => {
            tree.begin_child(format!("Ternary [{:?}]", t.span()));
            if let Some(cond) = t.condition() {
                build_expression(tree, &cond);
            }
            if let Some(then) = t.then_branch() {
                build_expression(tree, &then);
            }
            if let Some(else_) = t.else_branch() {
                build_expression(tree, &else_);
            }
            tree.end_child();
        }
        Expression::Parenthesis(p) => {
            tree.begin_child(format!("Parenthesis [{:?}]", p.span()));
            if let Some(inner) = p.inner() {
                build_expression(tree, &inner);
            }
            tree.end_child();
        }
        Expression::StringLiteral(s) => {
            tree.add_empty_child(format!("StringLiteral {:?} [{:?}]", s.value(), s.span()));
        }
        Expression::NumericLiteral(n) => {
            tree.add_empty_child(format!("NumericLiteral {:?} [{:?}]", n.text(), n.span()));
        }
        Expression::ArgumentRef(a) => {
            tree.add_empty_child(format!(
                "ArgumentRef {:?} is_string={} [{:?}]",
                a.text(),
                a.is_string(),
                a.span()
            ));
        }
    }
}
