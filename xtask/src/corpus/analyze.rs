//! Running the pipeline over one source and describing the resulting diagnostics.

use std::fmt;
use std::path::Path;

use codespan_reporting::diagnostic::Diagnostic;
use codespan_reporting::files::{Files as _, SimpleFile};
use lelwel_erabasic_ym::lexer::tokenize;
use lelwel_erabasic_ym::parser::Parser;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, clap::ValueEnum, serde::Serialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Run only the lexer (`tokenize`)
    Lex,
    /// Run the lexer and the parser
    Parse,
}

impl fmt::Display for Stage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use clap::ValueEnum as _;
        let value = self.to_possible_value().expect("no variant is skipped");
        f.write_str(value.get_name())
    }
}

/// Diagnostics are grouped by stage and message. Displayed as `[stage] message`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
pub struct Kind {
    pub stage: Stage,
    pub message: String,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.stage, self.message)
    }
}

/// One diagnostic; also the line format of `{stage}-diagnostics.jsonl`.
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Record {
    pub file: String,
    #[serde(flatten)]
    pub kind: Kind,
    /// 1-based line of the primary label's start.
    pub line: usize,
    /// 1-based column of the primary label's start.
    pub col: usize,
    pub start: usize,
    pub end: usize,
    /// Source text covered by the primary label.
    pub text: String,
}

impl Record {
    /// Describes `diag` by its first label (or an empty span at the start of `file`).
    pub fn new(file: &SimpleFile<&str, &str>, stage: Stage, diag: &Diagnostic<()>) -> Self {
        let span = diag.labels.first().map_or(0..0, |l| l.range.clone());
        let loc = file.location((), span.start).ok();
        Self {
            file: file.name().to_string(),
            kind: Kind {
                stage,
                message: diag.message.clone(),
            },
            line: loc.as_ref().map_or(0, |l| l.line_number),
            col: loc.as_ref().map_or(0, |l| l.column_number),
            text: file
                .source()
                .get(span.clone())
                .unwrap_or_default()
                .to_string(),
            start: span.start,
            end: span.end,
        }
    }
}

pub fn is_script(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    ext.eq_ignore_ascii_case("erb") || ext.eq_ignore_ascii_case("erh")
}

/// Runs the pipeline up to `stage` and tags each diagnostic with the stage it came from.
pub fn diagnose(stage: Stage, source: &str) -> Vec<(Stage, Diagnostic<()>)> {
    let mut lex = Vec::new();
    let mut parse = Vec::new();
    match stage {
        Stage::Lex => drop(tokenize(source, &mut lex)),
        Stage::Parse => drop(Parser::new(source, &mut lex).parse(&mut parse)),
    }
    let lex = lex.into_iter().map(|d| (Stage::Lex, d));
    let parse = parse.into_iter().map(|d| (Stage::Parse, d));
    lex.chain(parse).collect()
}
