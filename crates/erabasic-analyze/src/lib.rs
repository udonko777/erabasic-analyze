//! The application-facing entry point of erabasic-analyze.
//!
//! Front-ends such as `dump`, the language server and `xtask corpus` depend
//! on this crate instead of wiring the lower-level crates together themselves.
//!
//! Loading and parsing are separate steps because the CST borrows the source
//! text: the caller owns the [`Decoded`] returned by [`load`] and lends its
//! text to [`parse`].

pub mod line_index;

use std::io;
use std::path::Path;

use diagnostics::ToDiagnostic;
pub use diagnostics::{self, Diagnostic, Locale, Severity};
use syntax::lexer::{ErrorSink, tokenize};
use syntax::parser::{Cst, Parser};
use syntax::syntax_error::SyntaxError;

pub use ast;
use ast::File;
pub use encoding_resolve::{Decoded, SourceEncoding, decode};

/// Reads the file at `path` and decodes it into UTF-8.
pub fn load(path: impl AsRef<Path>) -> io::Result<Decoded> {
    Ok(decode(std::fs::read(path)?))
}

/// The result of parsing a source text: its CST and the syntax errors found.
pub struct Parse<'a> {
    cst: Cst<'a>,
    errors: Vec<SyntaxError>,
}

impl<'a> Parse<'a> {
    /// The concrete syntax tree, also with the parts that had errors.
    pub fn cst(&self) -> &Cst<'a> {
        &self.cst
    }

    /// The syntax errors as diagnostics, with their messages in `locale`.
    pub fn diagnostics(&self, locale: Locale) -> Vec<Diagnostic> {
        self.errors
            .iter()
            .map(|e| e.to_diagnostic(locale))
            .collect()
    }

    /// The code that parses but cannot mean anything, as diagnostics with
    /// their messages in `locale`.
    ///
    /// Not part of [`Parse::diagnostics`], which only has the syntax errors.
    pub fn semantic_diagnostics(&self, locale: Locale) -> Vec<Diagnostic> {
        semantics::check(File::root(&self.cst), &self.errors)
            .iter()
            .map(|e| e.to_diagnostic(locale))
            .collect()
    }

    /// Like [`Parse::diagnostics`], with the phase that found each one.
    pub fn diagnostics_by_phase(&self, locale: Locale) -> Vec<(Phase, Diagnostic)> {
        self.errors
            .iter()
            .map(|e| (Phase::of(e), e.to_diagnostic(locale)))
            .collect()
    }
}

/// The step of the analysis that found a diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Lex,
    Parse,
}

impl Phase {
    fn of(error: &SyntaxError) -> Self {
        match error {
            SyntaxError::Lex { .. } => Self::Lex,
            SyntaxError::Parse { .. } => Self::Parse,
        }
    }
}

/// Parses `text`.
pub fn parse(text: &str) -> Parse<'_> {
    let mut errors = Vec::new();
    let cst = Parser::new(text, &mut errors).parse(&mut errors);
    Parse { cst, errors }
}

/// Runs only the lexer on `text` and returns its errors as diagnostics, with
/// their messages in `locale`.
///
/// For tools that look at the lexer on its own; [`parse`] reports these
/// errors too.
pub fn lex_diagnostics(text: &str, locale: Locale) -> Vec<Diagnostic> {
    let mut errors = ErrorSink::default();
    tokenize(text, &mut errors);
    errors
        .into_iter()
        .map(|(kind, span)| SyntaxError::Lex { kind, span }.to_diagnostic(locale))
        .collect()
}
