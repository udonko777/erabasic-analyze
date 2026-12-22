use syntax::lexer::Token;
use syntax::parser::*;

use std::io::{self, BufWriter, Read as _, Write};

use clap::Parser as _;
use erabasic_analyze::Locale;

/// Which tree to print.
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum TreeKind {
    /// The raw concrete syntax tree.
    Cst,
    /// The typed AST.
    Ast,
}

/// Parses an erabasic script and prints its concrete syntax tree or typed AST.
#[derive(clap::Parser)]
struct Cli {
    /// Path to the erabasic source file, or `-` to read from standard input
    path: String,

    /// Which tree to print
    #[arg(long, value_enum, default_value = "cst")]
    tree: TreeKind,

    /// Hide whitespace/skip tokens in the CST output
    #[arg(long)]
    hide_skip: bool,

    /// Language of the diagnostics: `en`, `ja` or `zh-cn`.
    /// Defaults to the language of `LC_ALL` / `LC_MESSAGES` / `LANG`, or English
    #[arg(long, value_parser = parse_locale)]
    lang: Option<Locale>,
}

fn parse_locale(tag: &str) -> Result<Locale, String> {
    Locale::from_tag(tag).ok_or_else(|| {
        let tags: Vec<_> = Locale::ALL.iter().map(|l| l.tag()).collect();
        format!("expected one of: {}", tags.join(", "))
    })
}

fn write_cst(out: &mut impl Write, cst: &Cst<'_>, hide_skip: bool) -> io::Result<()> {
    const DEPTH: &str = "    ";
    fn rec(
        out: &mut impl Write,
        cst: &Cst<'_>,
        node_ref: NodeRef,
        indent: usize,
        hide_skip: bool,
    ) -> io::Result<()> {
        match cst.get(node_ref) {
            Node::Rule(rule, _) => {
                let span = cst.span(node_ref);
                writeln!(out, "{}{rule:?} [{span:?}]", DEPTH.repeat(indent))?;
                for child_node_ref in cst.children(node_ref) {
                    rec(out, cst, child_node_ref, indent + 1, hide_skip)?;
                }
            }
            Node::Token(token, _) => {
                if hide_skip && token == Token::Whitespace {
                    return Ok(());
                }
                let span = cst.span(node_ref);
                let text = &cst.source()[span.clone()];
                writeln!(out, "{}{token:?} {text:?} [{span:?}]", DEPTH.repeat(indent))?;
            }
        }
        Ok(())
    }
    rec(out, cst, NodeRef::ROOT, 0, hide_skip)
}

fn main() -> std::io::Result<()> {
    let cli = Cli::parse();

    let (name, source) = if cli.path == "-" {
        let mut bytes = Vec::new();
        std::io::stdin().read_to_end(&mut bytes)?;
        ("<stdin>", erabasic_analyze::decode(bytes))
    } else {
        (cli.path.as_str(), erabasic_analyze::load(&cli.path)?)
    };
    if source.had_errors {
        eprintln!(
            "warning: {name}: malformed {:?} sequences were replaced with U+FFFD",
            source.encoding
        );
    }
    let parse = erabasic_analyze::parse(&source.text);
    let cst = parse.cst();
    let mut out = BufWriter::new(io::stdout().lock());
    let written = match cli.tree {
        TreeKind::Cst => write_cst(&mut out, cst, cli.hide_skip),
        TreeKind::Ast => write!(out, "{}", ast::debug::render(cst)),
    }
    .and_then(|()| out.flush());
    match written {
        // The reader went away (e.g. `cargo dump file | head`): stop writing the tree
        // quietly, like other Unix tools do. Diagnostics still go to stderr.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => {}
        other => other?,
    }
    let locale = cli.lang.unwrap_or_else(Locale::from_env);
    let mut diags = parse.diagnostics(locale);
    diags.extend(parse.semantic_diagnostics(locale));
    erabasic_analyze::diagnostics::eprint(name, &source.text, &diags);

    Ok(())
}
