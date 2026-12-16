//! Running the pipeline over one source and describing the resulting diagnostics.

use std::fmt;
use std::path::Path;

use diagnostics::files::{Files as _, SimpleFile};
use diagnostics::{Diagnostic, Locale, ToDiagnostic as _};
use syntax::lexer::{ErrorSink, tokenize};
use syntax::parser::{Parser, SyntaxError};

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

/// Diagnostics are grouped by stage, code and message (a parse error's
/// message varies with what was expected, under one code).
/// Displayed as `[stage] code: message`, or `[stage] message` without a code.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
pub struct Kind {
    pub stage: Stage,
    pub code: Option<String>,
    pub message: String,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] ", self.stage)?;
        if let Some(code) = &self.code {
            write!(f, "{code}: ")?;
        }
        f.write_str(&self.message)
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
    pub fn new(file: &SimpleFile<&str, &str>, stage: Stage, diag: &Diagnostic) -> Self {
        let span = diag.labels.first().map_or(0..0, |l| l.range.clone());
        let loc = file.location((), span.start).ok();
        Self {
            file: file.name().to_string(),
            kind: Kind {
                stage,
                code: diag.code.clone(),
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
///
/// Messages are in English, so that reports do not depend on the environment.
pub fn diagnose(stage: Stage, source: &str) -> Vec<(Stage, Diagnostic)> {
    match stage {
        Stage::Lex => {
            let mut errors = ErrorSink::default();
            tokenize(source, &mut errors);
            errors
                .into_iter()
                .map(|(kind, span)| {
                    (
                        Stage::Lex,
                        SyntaxError::Lex { kind, span }.to_diagnostic(Locale::En),
                    )
                })
                .collect()
        }
        Stage::Parse => {
            let mut errors = Vec::new();
            Parser::new(source, &mut errors).parse(&mut errors);
            errors
                .iter()
                .map(|e| {
                    let stage = match e {
                        SyntaxError::Lex { .. } => Stage::Lex,
                        SyntaxError::Parse { .. } => Stage::Parse,
                    };
                    (stage, e.to_diagnostic(Locale::En))
                })
                .collect()
        }
    }
}
