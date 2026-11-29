//! Snapshots of the typed AST for every fixture.
//!
//! Each snapshot ends with an `--- uncovered ---` section listing the CST
//! rule nodes the AST never reached, i.e. content it silently drops.

use lelwel_erabasic_ym::parser::Parser;

fn render(source: &str) -> String {
    let mut diags = vec![];
    let cst = Parser::new(source, &mut diags).parse(&mut diags);
    ast::debug::render(&cst).to_string()
}

#[test]
fn ast_fixtures() {
    insta::glob!("../fixtures", "**/*.erb", |path| {
        let source = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(render(&source));
    });
}
