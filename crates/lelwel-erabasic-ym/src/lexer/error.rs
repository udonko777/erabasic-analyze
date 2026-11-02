use crate::model::Span;
use crate::model::diagnostic::{Diagnostic, Label};

#[derive(Debug, Clone, PartialEq, Default)]
pub enum LexerError {
    #[default]
    Invalid,
    UnterminatedString,
    MissingCharacterAfterEscape, // TODO: add more errors if required
}

impl LexerError {
    pub fn into_diagnostic(self, span: Span) -> Diagnostic<()> {
        match self {
            Self::Invalid => Diagnostic::error()
                .with_message("invalid token")
                .with_label(Label::primary((), span)),
            Self::UnterminatedString => Diagnostic::error()
                .with_message("unterminated string")
                .with_label(Label::primary((), span)),
            Self::MissingCharacterAfterEscape => Diagnostic::error()
                .with_message("missing character after escape character")
                .with_label(Label::primary((), span)),
        }
    }
}
