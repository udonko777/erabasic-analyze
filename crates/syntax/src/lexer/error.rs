use crate::model::Severity;
use crate::model::Span;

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
    MissingYenAtHash,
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
    /// How serious the error is, following Emuera (some are only warnings there).
    pub fn severity(&self) -> Severity {
        match self {
            Self::Invalid => Severity::Error,
            Self::UnterminatedString => Severity::Error,
            Self::MissingCharacterAfterEscape => Severity::Error,
            Self::UnterminatedFormString => Severity::Error,
            Self::UnterminatedFormPercent => Severity::Error,
            Self::UnterminatedFormBrace => Severity::Error,
            Self::MissingYenAtQuestion => Severity::Error,
            Self::UnterminatedYenAt => Severity::Error,
            Self::MissingYenAtHash => Severity::Warning,
            Self::UnexpectedContinuationEnd => Severity::Error,
            Self::UnexpectedContinuation => Severity::Error,
            Self::CharacterAfterContinuation => Severity::Error,
            Self::CharacterAfterContinuationEnd => Severity::Error,
            Self::NotCloseLineContinuation => Severity::Error,
            Self::UnterminatedRenameRef => Severity::Error,
            Self::CharacterAfterSkipDirective => Severity::Warning,
            Self::UnterminatedSkip => Severity::Warning,
            Self::UnexpectedSkipEnd => Severity::Warning,
            Self::CharacterAfterConditionalDirective => Severity::Warning,
            Self::UnterminatedConditionalDirective => Severity::Warning,
        }
    }
}

/// Collects the errors reported by the lexer together with their spans,
/// in parallel like the lexer keeps tokens and their spans.
#[derive(Default, Debug)]
pub struct ErrorSink {
    errors: Vec<LexerError>,
    spans: Vec<Span>,
}

impl ErrorSink {
    /// Reports `err` at `span`.
    pub(super) fn push(&mut self, err: LexerError, span: Span) {
        self.errors.push(err);
        self.spans.push(span);
    }
}

impl IntoIterator for ErrorSink {
    type Item = (LexerError, Span);
    type IntoIter = std::iter::Zip<std::vec::IntoIter<LexerError>, std::vec::IntoIter<Span>>;

    /// Each collected error paired with its span, in the order reported.
    fn into_iter(self) -> Self::IntoIter {
        self.errors.into_iter().zip(self.spans)
    }
}
