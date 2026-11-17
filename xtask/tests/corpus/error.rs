use std::ops::Range;

use codespan_reporting::diagnostic::{Diagnostic, Label};

/// An error diagnostic with a single primary label.
pub(super) fn error(message: &str, range: Range<usize>) -> Diagnostic<()> {
    Diagnostic::error()
        .with_message(message)
        .with_label(Label::primary((), range))
}
