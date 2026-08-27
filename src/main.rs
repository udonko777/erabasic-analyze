use lelwel_erabasic_ym::lexer::Token;
use lelwel_erabasic_ym::parser::*;

use codespan_reporting::files::SimpleFile;
use codespan_reporting::term::termcolor::{ColorChoice, StandardStream};
use codespan_reporting::term::{self, Config};

fn print_cst(cst: &Cst<'_>, hide_skip: bool) {
    const DEPTH: &str = "    ";
    fn rec(cst: &Cst<'_>, node_ref: NodeRef, indent: usize, hide_skip: bool) {
        match cst.get(node_ref) {
            Node::Rule(rule, _) => {
                let span = cst.span(node_ref);
                println!("{}{rule:?} [{span:?}]", DEPTH.repeat(indent));
                for child_node_ref in cst.children(node_ref) {
                    rec(cst, child_node_ref, indent + 1, hide_skip);
                }
            }
            Node::Token(token, _) => {
                if hide_skip && token == Token::Whitespace {
                    return;
                }
                let span = cst.span(node_ref);
                let text = &cst.source()[span.clone()];
                println!("{}{token:?} {text:?} [{span:?}]", DEPTH.repeat(indent));
            }
        }
    }
    rec(cst, NodeRef::ROOT, 0, hide_skip);
}

fn main() -> std::io::Result<()> {
    let mut path = None;
    let mut hide_skip = false;
    for arg in std::env::args().skip(1) {
        if arg == "--hide-skip" {
            hide_skip = true;
        } else {
            path = Some(arg);
        }
    }
    let Some(path) = path else {
        std::process::exit(1);
    };

    let source = std::fs::read_to_string(&path)?;
    let mut diags = vec![];
    let cst = Parser::new(&source, &mut diags).parse(&mut diags);
    print_cst(&cst, hide_skip);

    let writer = StandardStream::stderr(ColorChoice::Auto);
    let config = Config::default();
    let file = SimpleFile::new(&path, &source);
    for diag in diags.iter() {
        term::emit_to_write_style(&mut writer.lock(), &config, &file, diag).unwrap();
    }
    Ok(())
}
