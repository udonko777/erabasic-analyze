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
    /// A line starting with `}` outside a line continuation block.
    UnexpectedContinuationEnd,
    /// Characters other than `{` on the opening line of a line continuation.
    CharacterAfterContinuation,
    /// A line consisting solely of `{` inside a line continuation block.
    UnexpectedContinuation,
    /// Characters other than `}` on the closing line of a line continuation.
    CharacterAfterContinuationEnd,
    /// A line continuation block without the closing `}` line.
    NotCloseLineContinuation,
    /// `[[…` without the closing `]]`.
    UnterminatedRenameRef,
    /// Characters after `[SKIPSTART]` / `[SKIPEND]` (a warning in Emuera).
    CharacterAfterSkipDirective,
    /// A `[SKIPSTART]` without the closing `[SKIPEND]` (a warning in Emuera).
    UnterminatedSkip,
    /// A `[SKIPEND]` without the opening `[SKIPSTART]` (a warning in Emuera).
    UnexpectedSkipEnd,
    /// Characters after a conditional directive's `]` (a warning in Emuera).
    CharacterAfterConditionalDirective,
    /// A conditional directive without the closing `]` (a warning in Emuera).
    UnterminatedConditionalDirective,
    // TODO: add more errors if required
}

impl LexerError {
    pub(super) fn into_diagnostic(self, span: Span) -> Diagnostic<()> {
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
            Self::UnexpectedContinuationEnd => (
                Diagnostic::error(),
                "unexpected `}` outside a line continuation",
            ),
            Self::CharacterAfterContinuation => (
                Diagnostic::error(),
                "the opening line of a line continuation must contain only `{`",
            ),
            Self::UnexpectedContinuation => {
                (Diagnostic::error(), "line continuations cannot be nested")
            }
            Self::CharacterAfterContinuationEnd => (
                Diagnostic::error(),
                "the closing line of a line continuation must contain only `}`",
            ),
            Self::NotCloseLineContinuation => (
                Diagnostic::error(),
                "unterminated line continuation: missing closing `}` line",
            ),
            Self::UnterminatedRenameRef => (Diagnostic::error(), "missing closing `]]`"),
            Self::CharacterAfterSkipDirective => (
                Diagnostic::warning(),
                "characters after a `[SKIPSTART]` / `[SKIPEND]` directive are ignored",
            ),
            Self::UnterminatedSkip => (
                Diagnostic::warning(),
                "unterminated `[SKIPSTART]`: missing `[SKIPEND]`; the rest of the file is skipped",
            ),
            Self::UnexpectedSkipEnd => (
                Diagnostic::warning(),
                "`[SKIPEND]` without a matching `[SKIPSTART]` is ignored",
            ),
            Self::CharacterAfterConditionalDirective => (
                Diagnostic::warning(),
                "characters after a conditional directive are ignored",
            ),
            Self::UnterminatedConditionalDirective => (
                Diagnostic::warning(),
                "missing closing `]` of a conditional directive",
            ),
        };
        diagnostic
            .with_message(message)
            .with_label(Label::primary((), span))
    }
}
