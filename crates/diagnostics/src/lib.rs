//! Turns the errors of every analysis stage into user-facing [`Diagnostic`]s
//! and renders them.
//!
//! The lower crates report plain error values (such as
//! [`syntax::parser::SyntaxError`]) without messages or presentation. This
//! crate owns how they read: their messages, in each [`Locale`], their
//! codes and rendering.
//!
//! [`Diagnostic`] is a plain value of this crate, so that front-ends do not
//! depend on the rendering library, which stays an implementation detail of
//! [`render`] and [`eprint`].

mod locale;
mod messages;

pub use locale::Locale;

use std::io::IsTerminal as _;
use std::ops::Range;

use codespan_reporting::diagnostic::Label;
use codespan_reporting::files::SimpleFile;
use codespan_reporting::term::termcolor::{ColorChoice, StandardStream};
use codespan_reporting::term::{self, Config};
use semantics::{SemanticError, SemanticErrorKind};
use syntax::lexer::LexerError;
use syntax::parser::ParseError;
use syntax::syntax_error::SyntaxError;

/// How serious a [`Diagnostic`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Error,
    Warning,
}

/// A problem in the source, ready to be shown to the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    /// The stable code, such as `EB1001` (see "Diagnostic codes" below).
    pub code: &'static str,
    /// The message, in the locale it was made for.
    pub message: String,
    /// The byte range of the source the diagnostic points at.
    pub span: Range<usize>,
    /// Other places in the source that explain the diagnostic, such as where
    /// an unclosed block ends.
    pub labels: Vec<SecondaryLabel>,
}

/// A place in the source, other than its own, that a [`Diagnostic`] refers to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecondaryLabel {
    /// The byte range of the source.
    pub span: Range<usize>,
    /// What the place has to do with the diagnostic, in the diagnostic's locale.
    pub message: String,
}

impl Diagnostic {
    fn to_codespan(&self) -> codespan_reporting::diagnostic::Diagnostic<()> {
        let severity = match self.severity {
            Severity::Error => codespan_reporting::diagnostic::Severity::Error,
            Severity::Warning => codespan_reporting::diagnostic::Severity::Warning,
        };
        codespan_reporting::diagnostic::Diagnostic::new(severity)
            .with_code(self.code)
            .with_message(&self.message)
            .with_label(Label::primary((), self.span.clone()))
            .with_labels(
                self.labels
                    .iter()
                    .map(|l| Label::secondary((), l.span.clone()).with_message(&l.message))
                    .collect(),
            )
    }
}

/// An error that can be shown to the user as a [`Diagnostic`].
pub trait ToDiagnostic {
    /// The diagnostic, with its message in `locale`.
    fn to_diagnostic(&self, locale: Locale) -> Diagnostic;
}

impl ToDiagnostic for SyntaxError {
    fn to_diagnostic(&self, locale: Locale) -> Diagnostic {
        let (code, message) = match self {
            Self::Lex { kind, .. } => (lexer_code(kind), messages::lexer(locale, kind).to_owned()),
            Self::Parse { kind, .. } => (parse_code(kind), messages::parse(locale, kind)),
        };
        let (span, labels) = match self {
            // Points at the keyword left open, which is easier to find than
            // where the block runs out (often the end of the file).
            Self::Parse {
                kind: ParseError::UnclosedBlock { block, open, found },
                span,
            } => (
                open.clone(),
                vec![SecondaryLabel {
                    span: span.clone(),
                    message: messages::unclosed_block_found(locale, *block, *found),
                }],
            ),
            _ => (self.span().clone(), Vec::new()),
        };
        Diagnostic {
            severity: severity(self.severity()),
            code,
            message,
            span,
            labels,
        }
    }
}

impl ToDiagnostic for SemanticError {
    fn to_diagnostic(&self, locale: Locale) -> Diagnostic {
        Diagnostic {
            severity: severity(self.severity()),
            code: semantic_code(&self.kind),
            message: messages::semantic(locale, &self.kind).to_owned(),
            span: self.span.clone(),
            labels: Vec::new(),
        }
    }
}

fn severity(severity: syntax::model::Severity) -> Severity {
    match severity {
        syntax::model::Severity::Error => Severity::Error,
        syntax::model::Severity::Warning => Severity::Warning,
    }
}

// Diagnostic codes
//
// Every diagnostic carries a stable, language-independent code such as
// `EB1001`, so it can be looked up and grouped whatever language its message
// is shown in. `EB1xxx` are lexer errors, `EB2xxx` parser errors and `EB3xxx`
// semantic errors.
//
// A code never changes its meaning: never renumber or reuse one. A removed
// diagnostic leaves its code unused, and a new one takes the next free code.

fn parse_code(err: &ParseError) -> &'static str {
    match err {
        ParseError::InvalidSyntax { .. } => "EB2001",
        ParseError::UnclosedBlock { .. } => "EB2002",
    }
}

fn semantic_code(err: &SemanticErrorKind) -> &'static str {
    match err {
        SemanticErrorKind::BreakOutsideLoop => "EB3001",
        SemanticErrorKind::ContinueOutsideLoop => "EB3002",
        SemanticErrorKind::ReturnInMethod => "EB3003",
        SemanticErrorKind::ReturnFOutsideMethod => "EB3004",
    }
}

fn lexer_code(err: &LexerError) -> &'static str {
    match err {
        LexerError::Invalid => "EB1001",
        LexerError::UnterminatedString => "EB1002",
        LexerError::MissingCharacterAfterEscape => "EB1003",
        LexerError::UnterminatedFormString => "EB1004",
        LexerError::UnterminatedFormPercent => "EB1005",
        LexerError::UnterminatedFormBrace => "EB1006",
        LexerError::MissingYenAtQuestion => "EB1007",
        LexerError::UnterminatedYenAt => "EB1008",
        LexerError::MissingYenAtHash => "EB1009",
        LexerError::UnexpectedContinuationEnd => "EB1010",
        LexerError::CharacterAfterContinuation => "EB1011",
        LexerError::UnexpectedContinuation => "EB1012",
        LexerError::CharacterAfterContinuationEnd => "EB1013",
        LexerError::NotCloseLineContinuation => "EB1014",
        LexerError::UnterminatedRenameRef => "EB1015",
        LexerError::CharacterAfterSkipDirective => "EB1016",
        LexerError::UnterminatedSkip => "EB1017",
        LexerError::UnexpectedSkipEnd => "EB1018",
        LexerError::CharacterAfterConditionalDirective => "EB1019",
        LexerError::UnterminatedConditionalDirective => "EB1020",
    }
}

/// Renders `diags` on the file `source` (shown as `name`) without color.
pub fn render(name: &str, source: &str, diags: &[Diagnostic]) -> String {
    let file = SimpleFile::new(name, source);
    let config = Config::default();
    let mut out = String::new();
    for diag in diags {
        if let Err(e) = term::emit_to_string(&mut out, &config, &file, &diag.to_codespan()) {
            out.push_str(&format!("<failed to render diagnostic: {e}>\n"));
        }
    }
    out
}

/// Prints `diags` on the file `source` (shown as `name`) to stderr, in color
/// if stderr is a terminal.
pub fn eprint(name: &str, source: &str, diags: &[Diagnostic]) {
    // `ColorChoice::Auto` only looks at environment variables such as `TERM`/`NO_COLOR`,
    // so also check that stderr is actually a terminal before emitting color codes.
    let color = if std::io::stderr().is_terminal() {
        ColorChoice::Auto
    } else {
        ColorChoice::Never
    };
    let writer = StandardStream::stderr(color);
    let config = Config::default();
    let file = SimpleFile::new(name, source);
    for diag in diags {
        // Like `eprintln!`, there is nothing better to do if stderr fails.
        let _ = term::emit_to_write_style(&mut writer.lock(), &config, &file, &diag.to_codespan());
    }
}
