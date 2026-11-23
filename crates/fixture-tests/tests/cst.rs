use lelwel_erabasic_ym::parser::Parser;

fn render(source: &str) -> String {
    let mut diags = vec![];
    let cst = Parser::new(source, &mut diags).parse(&mut diags);

    let mut out = format!("{cst}");

    if !diags.is_empty() {
        use codespan_reporting::files::SimpleFile;
        use codespan_reporting::term::termcolor::Buffer;
        use codespan_reporting::term::{self, Config};

        let file = SimpleFile::new("fixture.erb", source);
        let mut buf = Buffer::no_color();
        for diag in &diags {
            term::emit_to_write_style(&mut buf, &Config::default(), &file, diag).unwrap();
        }
        out.push_str("\n--- diagnostics ---\n");
        out.push_str(&String::from_utf8_lossy(buf.as_slice()));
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
