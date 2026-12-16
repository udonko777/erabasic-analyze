//! The application-facing entry point of erabasic-analyze.
//!
//! Front-ends such as `dump` (and, later, the language server) depend on
//! this crate instead of wiring the lower-level crates together themselves.
//!
//! Loading and parsing are separate steps because the CST borrows the source
//! text: the caller owns the [`Decoded`] returned by [`load`] and lends it to
//! [`parse`].

use std::io;
use std::path::Path;

use diagnostics::ToDiagnostic;
pub use diagnostics::{self, Diagnostic, Locale, Severity};
use syntax::parser::{Cst, Parser, SyntaxError};

pub use ast;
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
}

/// Parses `source`.
pub fn parse(source: &Decoded) -> Parse<'_> {
    parse_text(&source.text)
}

/// Parses already-decoded `text`.
///
/// For callers that receive text instead of bytes, such as the language
/// server, which gets document contents from the editor.
pub fn parse_text(text: &str) -> Parse<'_> {
    let mut errors = Vec::new();
    let cst = Parser::new(text, &mut errors).parse(&mut errors);
    Parse { cst, errors }
}
