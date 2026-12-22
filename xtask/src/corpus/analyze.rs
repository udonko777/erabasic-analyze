//! Running the pipeline over one source and describing the resulting diagnostics.

use std::fmt;
use std::path::Path;

use erabasic_analyze::line_index::{ColumnUnit, LineIndex};
use erabasic_analyze::{Diagnostic, Locale, Phase};

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, clap::ValueEnum, serde::Serialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Run only the lexer (`tokenize`)
    Lex,
    /// Run the lexer and the parser
    Parse,
    /// Run the lexer, the parser and the semantic checks
    Check,
}

impl From<Phase> for Stage {
    fn from(phase: Phase) -> Self {
        match phase {
            Phase::Lex => Self::Lex,
            Phase::Parse => Self::Parse,
        }
    }
}

impl fmt::Display for Stage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use clap::ValueEnum as _;
        let value = self.to_possible_value().expect("no variant is skipped");
        f.write_str(value.get_name())
    }
}

/// Diagnostics are grouped by stage, code and message (a parse error's
/// message varies with what was expected, under one code).
/// Displayed as `[stage] code: message`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
pub struct Kind {
    pub stage: Stage,
    pub code: String,
    pub message: String,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}: {}", self.stage, self.code, self.message)
    }
}

/// One diagnostic; also the line format of `{stage}-diagnostics.jsonl`.
#[derive(Debug, PartialEq, Eq, serde::Serialize)]
pub struct Record {
    pub file: String,
    #[serde(flatten)]
    pub kind: Kind,
    /// 1-based line of the diagnostic's start.
    pub line: usize,
    /// 1-based column of the diagnostic's start.
    pub col: usize,
    pub start: usize,
    pub end: usize,
    /// Source text covered by the diagnostic.
    pub text: String,
}

impl Record {
    /// Describes `diag` by its span in the file `file`, whose text `index` indexes.
    pub fn new(file: &str, index: &LineIndex<'_>, stage: Stage, diag: &Diagnostic) -> Self {
        let span = diag.span.clone();
        let loc = index.line_col(span.start, ColumnUnit::Char);
        Self {
            file: file.to_owned(),
            kind: Kind {
                stage,
                code: diag.code.to_owned(),
                message: diag.message.clone(),
            },
            line: loc.line + 1,
            col: loc.col + 1,
            text: index
                .text()
                .get(span.clone())
                .unwrap_or_default()
                .to_owned(),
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
///
/// Messages are in English, so that reports do not depend on the environment.
pub fn diagnose(stage: Stage, source: &str) -> Vec<(Stage, Diagnostic)> {
    match stage {
        Stage::Lex => erabasic_analyze::lex_diagnostics(source, Locale::En)
            .into_iter()
            .map(|diag| (Stage::Lex, diag))
            .collect(),
        Stage::Parse => erabasic_analyze::parse(source)
            .diagnostics_by_phase(Locale::En)
            .into_iter()
            .map(|(phase, diag)| (phase.into(), diag))
            .collect(),
        Stage::Check => {
            let parse = erabasic_analyze::parse(source);
            let syntax = parse
                .diagnostics_by_phase(Locale::En)
                .into_iter()
                .map(|(phase, diag)| (phase.into(), diag));
            let semantic = parse
                .semantic_diagnostics(Locale::En)
                .into_iter()
                .map(|diag| (Stage::Check, diag));
            syntax.chain(semantic).collect()
        }
    }
}
