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
use syntax::parser::{Cst, Parser};

pub use ast;
pub use encoding_resolve::{Decoded, SourceEncoding, decode};

/// Reads the file at `path` and decodes it into UTF-8.
pub fn load(path: impl AsRef<Path>) -> io::Result<Decoded> {
    Ok(decode(std::fs::read(path)?))
}

/// Parses `source`, appending any syntax errors to `diags` with their
/// messages in `locale`.
pub fn parse<'a>(source: &'a Decoded, locale: Locale, diags: &mut Vec<Diagnostic>) -> Cst<'a> {
    parse_text(&source.text, locale, diags)
}

/// Parses already-decoded `text`, appending any syntax errors to `diags`
/// with their messages in `locale`.
///
/// For callers that receive text instead of bytes, such as the language
/// server, which gets document contents from the editor.
pub fn parse_text<'a>(text: &'a str, locale: Locale, diags: &mut Vec<Diagnostic>) -> Cst<'a> {
    let mut errors = Vec::new();
    let cst = Parser::new(text, &mut errors).parse(&mut errors);
    diags.extend(errors.iter().map(|e| e.to_diagnostic(locale)));
    cst
}
