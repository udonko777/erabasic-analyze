use ast::{AstNode, Definition, Expression, File, InnerDefinitionKind, PreProcessorKind};
use lelwel_erabasic_ym::parser::{NodeRef, Parser};

use codespan_reporting::files::SimpleFile;
use codespan_reporting::term::termcolor::{ColorChoice, StandardStream};
use codespan_reporting::term::{self, Config};

const DEPTH: &str = "    ";

fn print_file(file: &File<'_>, indent: usize) {
    println!("{}File [{:?}]", DEPTH.repeat(indent), file.span());
    for def in file.definitions() {
        print_definition(&def, indent + 1);
    }
}

fn print_definition(def: &Definition<'_>, indent: usize) {
    match def {
        Definition::PreProcessor(pp) => print_pre_processor(pp, indent),
        Definition::Function(f) => print_function(f, indent),
        Definition::Expression(e) => print_expression(e, indent),
        Definition::LineTermination(lt) => {
            println!("{}LineTermination [{:?}]", DEPTH.repeat(indent), lt.span())
        }
        Definition::Error(e) => {
            println!("{}Error {:?} [{:?}]", DEPTH.repeat(indent), e.text(), e.span())
        }
    }
}

fn print_pre_processor(pp: &ast::PreProcessor<'_>, indent: usize) {
    let prefix = DEPTH.repeat(indent);
    match pp.kind() {
        Some(PreProcessorKind::DimNumeric(d)) => {
            println!(
                "{prefix}DimNumeric {:?} [{:?}]",
                d.name().and_then(|n| n.identifier()),
                d.span()
            );
            if let Some(init) = d.initializer() {
                print_expression(&init, indent + 1);
            }
        }
        Some(PreProcessorKind::DimString(d)) => {
            println!(
                "{prefix}DimString {:?} [{:?}]",
                d.name().and_then(|n| n.identifier()),
                d.span()
            );
            if let Some(init) = d.initializer() {
                print_expression(&init, indent + 1);
            }
        }
        Some(PreProcessorKind::EventModifier(m)) => {
            println!("{prefix}EventModifier {:?} [{:?}]", m.modifier(), m.span())
        }
        Some(PreProcessorKind::Block(b)) => {
            println!("{prefix}PreProcessorBlock [{:?}]", b.span());
            for def in b.definitions() {
                print_definition(&def, indent + 1);
            }
        }
        Some(PreProcessorKind::SpecialComment(c)) => {
            println!("{prefix}SpecialComment {:?} [{:?}]", c.text(), c.span())
        }
        None => println!("{prefix}PreProcessor(unrecognized) [{:?}]", pp.span()),
    }
}

fn print_function(f: &ast::Function<'_>, indent: usize) {
    let prefix = DEPTH.repeat(indent);
    println!("{prefix}Function {:?} [{:?}]", f.name(), f.span());
    for arg in f.arguments() {
        println!(
            "{}Argument {:?} default={:?}",
            DEPTH.repeat(indent + 1),
            arg.text(),
            arg.default().map(|e| e.text())
        );
    }
    if let Some(body) = f.body() {
        print_function_body(&body, indent + 1);
    }
}

fn print_function_body(body: &ast::FunctionBody<'_>, indent: usize) {
    let prefix = DEPTH.repeat(indent);
    println!("{prefix}FunctionBody [{:?}]", body.span());
    for inner in body.inner_definitions() {
        match inner.kind() {
            Some(InnerDefinitionKind::PreProcessor(pp)) => print_pre_processor(&pp, indent + 1),
            Some(InnerDefinitionKind::ReturnStatement(ret)) => {
                println!(
                    "{}ReturnStatement {:?} [{:?}]",
                    DEPTH.repeat(indent + 1),
                    ret.keyword(),
                    ret.span()
                );
                if let Some(e) = ret.expression() {
                    print_expression(&e, indent + 2);
                }
            }
            Some(InnerDefinitionKind::LineTermination(lt)) => println!(
                "{}LineTermination [{:?}]",
                DEPTH.repeat(indent + 1),
                lt.span()
            ),
            None => println!(
                "{}InnerDefinition(unrecognized) [{:?}]",
                DEPTH.repeat(indent + 1),
                inner.span()
            ),
        }
    }
    for err in body.errors() {
        println!(
            "{}Error {:?} [{:?}]",
            DEPTH.repeat(indent + 1),
            err.text(),
            err.span()
        );
    }
}

fn print_expression(e: &Expression<'_>, indent: usize) {
    let prefix = DEPTH.repeat(indent);
    match e {
        Expression::Binary(b) => {
            println!(
                "{prefix}Binary {:?} [{:?}]",
                b.operator().map(|o| o.text()),
                b.span()
            );
            if let Some(lhs) = b.lhs() {
                print_expression(&lhs, indent + 1);
            }
            if let Some(rhs) = b.rhs() {
                print_expression(&rhs, indent + 1);
            }
        }
        Expression::Unary(u) => {
            println!(
                "{prefix}Unary {:?} [{:?}]",
                u.operator().map(|o| o.text()),
                u.span()
            );
            if let Some(operand) = u.operand() {
                print_expression(&operand, indent + 1);
            }
        }
        Expression::Ternary(t) => {
            println!("{prefix}Ternary [{:?}]", t.span());
            if let Some(cond) = t.condition() {
                print_expression(&cond, indent + 1);
            }
            if let Some(then) = t.then_branch() {
                print_expression(&then, indent + 1);
            }
            if let Some(else_) = t.else_branch() {
                print_expression(&else_, indent + 1);
            }
        }
        Expression::Parenthesis(p) => {
            println!("{prefix}Parenthesis [{:?}]", p.span());
            if let Some(inner) = p.inner() {
                print_expression(&inner, indent + 1);
            }
        }
        Expression::StringLiteral(s) => {
            println!("{prefix}StringLiteral {:?} [{:?}]", s.value(), s.span())
        }
        Expression::NumericLiteral(n) => {
            println!("{prefix}NumericLiteral {:?} [{:?}]", n.text(), n.span())
        }
        Expression::ArgumentRef(a) => println!(
            "{prefix}ArgumentRef {:?} is_string={} [{:?}]",
            a.text(),
            a.is_string(),
            a.span()
        ),
    }
}

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: ast <file>");
        std::process::exit(1);
    };

    let source = std::fs::read_to_string(&path)?;
    let mut diags = vec![];
    let cst = Parser::new(&source, &mut diags).parse(&mut diags);
    let file = File::cast(NodeRef::ROOT, &cst).expect("root node is always `file`");
    print_file(&file, 0);

    let writer = StandardStream::stderr(ColorChoice::Auto);
    let config = Config::default();
    let src_file = SimpleFile::new(&path, &source);
    for diag in diags.iter() {
        term::emit_to_write_style(&mut writer.lock(), &config, &src_file, diag).unwrap();
    }
    Ok(())
}
