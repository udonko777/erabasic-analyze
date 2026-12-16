use diagnostics::{Locale, ToDiagnostic as _};
use syntax::parser::Parser;

fn render(source: &str) -> String {
    let mut errors = vec![];
    let cst = Parser::new(source, &mut errors).parse(&mut errors);
    // Snapshots pin the English messages; other locales are tested in `diagnostics`.
    let diags: Vec<_> = errors.iter().map(|e| e.to_diagnostic(Locale::En)).collect();

    let mut out = format!("{cst}");

    if !diags.is_empty() {
        out.push_str("\n--- diagnostics ---\n");
        out.push_str(&diagnostics::render("fixture.erb", source, &diags));
    }
    out
}

#[test]
fn parses_fixtures() {
    insta::glob!("../fixtures", "**/*.erb", |path| {
        let source = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(render(&source));
    });
}
