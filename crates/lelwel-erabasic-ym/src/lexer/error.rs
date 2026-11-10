use crate::model::Span;
use crate::model::diagnostic::{Diagnostic, Label};

#[derive(Debug, Clone, PartialEq, Default)]
pub enum LexerError {
    #[default]
    Invalid,
    UnterminatedString,
    MissingCharacterAfterEscape,
    /// `@"…` without the closing `"`.
    UnterminatedFormString,
    /// `%…` in FORM text without the closing `%`.
    UnterminatedFormPercent,
    /// `{…` in FORM text without the closing `}`.
    UnterminatedFormBrace,
    /// `\@ cond` without `?`.
    MissingYenAtQuestion,
    /// `\@ cond ? …` without the closing `\@`.
    UnterminatedYenAt,
    /// `\@ cond ? … \@` without `#` (a warning in Emuera).
    MissingYenAtSharp,
    // TODO: add more errors if required
}

impl LexerError {
    pub fn into_diagnostic(self, span: Span) -> Diagnostic<()> {
        let (diagnostic, message) = match self {
            Self::Invalid => (Diagnostic::error(), "invalid token"),
            Self::UnterminatedString => (Diagnostic::error(), "unterminated string"),
            Self::MissingCharacterAfterEscape => (
                Diagnostic::error(),
                "missing character after escape character",
            ),
            Self::UnterminatedFormString => (
                Diagnostic::error(),
                "unterminated formatted string: missing closing `\"`",
            ),
            Self::UnterminatedFormPercent => (Diagnostic::error(), "missing closing `%`"),
            Self::UnterminatedFormBrace => (Diagnostic::error(), "missing closing `}`"),
            Self::MissingYenAtQuestion => {
                (Diagnostic::error(), "missing `?` after `\\@` condition")
            }
            Self::UnterminatedYenAt => (Diagnostic::error(), "missing closing `\\@`"),
            Self::MissingYenAtSharp => (
                Diagnostic::warning(),
                "missing `#` in `\\@`; the false branch is treated as an empty string",
            ),
        };
        diagnostic
            .with_message(message)
            .with_label(Label::primary((), span))
    }
}
