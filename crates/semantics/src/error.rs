use syntax::model::{Severity, Span};

/// Code that parses but cannot mean anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticError {
    pub kind: SemanticErrorKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SemanticErrorKind {
    /// `BREAK` outside any loop.
    BreakOutsideLoop,
    /// `CONTINUE` outside any loop.
    ContinueOutsideLoop,
    /// `RETURN` in a `#FUNCTION` / `#FUNCTIONS` function.
    ReturnInMethod,
    /// `RETURNF` in a function without `#FUNCTION` / `#FUNCTIONS`.
    ReturnFOutsideMethod,
}

impl SemanticError {
    /// How serious the error is, following Emuera's warning levels
    /// (2 is an error, 1 a warning).
    pub fn severity(&self) -> Severity {
        match self.kind {
            SemanticErrorKind::BreakOutsideLoop
            | SemanticErrorKind::ContinueOutsideLoop
            | SemanticErrorKind::ReturnInMethod
            | SemanticErrorKind::ReturnFOutsideMethod => Severity::Error,
        }
    }
}
