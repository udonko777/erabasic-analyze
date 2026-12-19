use std::ops::Range;

use erabasic_analyze::{Diagnostic, Severity};

/// The code of every test diagnostic.
pub(super) const CODE: &str = "EB9999";

/// An error diagnostic at `range`.
pub(super) fn error(message: &str, range: Range<usize>) -> Diagnostic {
    Diagnostic {
        severity: Severity::Error,
        code: CODE,
        message: message.to_owned(),
        span: range,
        labels: Vec::new(),
    }
}
