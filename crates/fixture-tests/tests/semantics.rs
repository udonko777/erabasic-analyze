//! Snapshots of the semantic diagnostics for the fixtures of their own: the
//! other fixtures are fragments that would be full of them.

use erabasic_analyze::Locale;

fn render(source: &str) -> String {
    let parse = erabasic_analyze::parse(source);
    let mut diags = parse.diagnostics(Locale::En);
    diags.extend(parse.semantic_diagnostics(Locale::En));
    diagnostics::render("fixture.erb", source, &diags)
}

#[test]
fn semantics_fixtures() {
    insta::glob!("../fixtures-semantics", "**/*.erb", |path| {
        let source = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(render(&source));
    });
}
