//! Finds code that the grammar accepts but that cannot mean anything, such as
//! a `BREAK` outside any loop.
//!
//! The checks look at one function at a time, on the typed AST, and follow
//! Emuera: they report what it reports when it loads a script, not what is
//! merely suspicious (that would be a linter's job). Whatever depends on
//! something they cannot see is left alone.

mod error;
mod flow;

pub use error::{SemanticError, SemanticErrorKind};

use ast::AstNode as _;
use ast::{Definition, File, Function};
use syntax::model::{Severity, Span};
use syntax::parser::ParseError;
use syntax::syntax_error::SyntaxError;

/// Checks every function of `file`, in document order.
///
/// `syntax_errors` are the errors found while parsing `file`. A function
/// with one of them is skipped: its tree is not what the author meant, so
/// anything found there would only repeat the syntax error.
pub fn check(file: File<'_>, syntax_errors: &[SyntaxError]) -> Vec<SemanticError> {
    let broken: Vec<&Span> = syntax_errors
        .iter()
        .filter(|e| e.severity() == Severity::Error)
        .map(broken_span)
        .collect();
    let mut errors = Vec::new();
    for definition in file.definitions() {
        // Emuera does not check the lines before the first function.
        if let Definition::Function(function) = definition
            && !is_broken(&function, &broken)
        {
            flow::check(&function, &mut errors);
        }
    }
    errors
}

/// Where `error` broke the tree. An unclosed block is reported where the
/// closing keyword should have come, which may be past the function.
fn broken_span(error: &SyntaxError) -> &Span {
    match error {
        SyntaxError::Parse {
            kind: ParseError::UnclosedBlock { open, .. },
            ..
        } => open,
        _ => error.span(),
    }
}

/// Whether an error touches `function`. The end is inclusive, for the errors
/// at the end of the file.
fn is_broken(function: &Function<'_>, broken: &[&Span]) -> bool {
    let span = function.span();
    broken
        .iter()
        .any(|error| error.start <= span.end && span.start <= error.end)
}
