//! Turns the errors of every analysis stage into user-facing [`Diagnostic`]s
//! and renders them.
//!
//! The lower crates report plain error values (such as
//! [`syntax::parser::SyntaxError`]) without messages or presentation. This
//! crate owns how they read: their messages, labels and rendering.

use std::io::IsTerminal as _;

use codespan_reporting::files::SimpleFile;
use codespan_reporting::term::termcolor::{ColorChoice, StandardStream};
use codespan_reporting::term::{self, Config};
use syntax::lexer::LexerError;
use syntax::parser::SyntaxError;

pub use codespan_reporting::diagnostic::{Label, LabelStyle, Severity};
pub use codespan_reporting::files;

pub type Diagnostic = codespan_reporting::diagnostic::Diagnostic<()>;

/// An error that can be shown to the user as a [`Diagnostic`].
pub trait ToDiagnostic {
    fn to_diagnostic(&self) -> Diagnostic;
}

impl ToDiagnostic for SyntaxError {
    fn to_diagnostic(&self) -> Diagnostic {
        let diagnostic = match self {
            Self::Lex { kind, .. } => Diagnostic::new(severity(kind.severity()))
                .with_code(lexer_code(kind))
                .with_message(lexer_message(kind)),
            Self::Parse { message, .. } => Diagnostic::error()
                .with_code(PARSE_CODE)
                .with_message(message),
        };
        diagnostic.with_label(Label::primary((), self.span().clone()))
    }
}

fn severity(severity: syntax::model::Severity) -> Severity {
    match severity {
        syntax::model::Severity::Error => Severity::Error,
        syntax::model::Severity::Warning => Severity::Warning,
    }
}

// Diagnostic codes
//
// Every diagnostic carries a stable, language-independent code such as
// `EB1001`, so it can be looked up and grouped whatever language its message
// is shown in. `EB1xxx` are lexer errors and `EB2xxx` parser errors.
//
// A code never changes its meaning: never renumber or reuse one. A removed
// diagnostic leaves its code unused, and a new one takes the next free code.

/// The code of every grammar error from the generated parser, which only
/// gives a message.
const PARSE_CODE: &str = "EB2001";

fn lexer_code(err: &LexerError) -> &'static str {
    match err {
        LexerError::Invalid => "EB1001",
        LexerError::UnterminatedString => "EB1002",
        LexerError::MissingCharacterAfterEscape => "EB1003",
        LexerError::UnterminatedFormString => "EB1004",
        LexerError::UnterminatedFormPercent => "EB1005",
        LexerError::UnterminatedFormBrace => "EB1006",
        LexerError::MissingYenAtQuestion => "EB1007",
        LexerError::UnterminatedYenAt => "EB1008",
        LexerError::MissingYenAtHash => "EB1009",
        LexerError::UnexpectedContinuationEnd => "EB1010",
        LexerError::CharacterAfterContinuation => "EB1011",
        LexerError::UnexpectedContinuation => "EB1012",
        LexerError::CharacterAfterContinuationEnd => "EB1013",
        LexerError::NotCloseLineContinuation => "EB1014",
        LexerError::UnterminatedRenameRef => "EB1015",
        LexerError::CharacterAfterSkipDirective => "EB1016",
        LexerError::UnterminatedSkip => "EB1017",
        LexerError::UnexpectedSkipEnd => "EB1018",
        LexerError::CharacterAfterConditionalDirective => "EB1019",
        LexerError::UnterminatedConditionalDirective => "EB1020",
    }
}

fn lexer_message(err: &LexerError) -> &'static str {
    match err {
        LexerError::Invalid => "invalid token",
        LexerError::UnterminatedString => "unterminated string",
        LexerError::MissingCharacterAfterEscape => "missing character after escape character",
        LexerError::UnterminatedFormString => "unterminated formatted string: missing closing `\"`",
        LexerError::UnterminatedFormPercent => "missing closing `%`",
        LexerError::UnterminatedFormBrace => "missing closing `}`",
        LexerError::MissingYenAtQuestion => "missing `?` after `\\@` condition",
        LexerError::UnterminatedYenAt => "missing closing `\\@`",
        LexerError::MissingYenAtHash => {
            "missing `#` in `\\@`; the false branch is treated as an empty string"
        }
        LexerError::UnexpectedContinuationEnd => "unexpected `}` outside a line continuation",
        LexerError::CharacterAfterContinuation => {
            "the opening line of a line continuation must contain only `{`"
        }
        LexerError::UnexpectedContinuation => "line continuations cannot be nested",
        LexerError::CharacterAfterContinuationEnd => {
            "the closing line of a line continuation must contain only `}`"
        }
        LexerError::NotCloseLineContinuation => {
            "unterminated line continuation: missing closing `}` line"
        }
        LexerError::UnterminatedRenameRef => "missing closing `]]`",
        LexerError::CharacterAfterSkipDirective => {
            "characters after a `[SKIPSTART]` / `[SKIPEND]` directive are ignored"
        }
        LexerError::UnterminatedSkip => {
            "unterminated `[SKIPSTART]`: missing `[SKIPEND]`; the rest of the file is skipped"
        }
        LexerError::UnexpectedSkipEnd => "`[SKIPEND]` without a matching `[SKIPSTART]` is ignored",
        LexerError::CharacterAfterConditionalDirective => {
            "characters after a conditional directive are ignored"
        }
        LexerError::UnterminatedConditionalDirective => {
            "missing closing `]` of a conditional directive"
        }
    }
}

/// Renders `diags` on the file `source` (shown as `name`) without color.
pub fn render(name: &str, source: &str, diags: &[Diagnostic]) -> String {
    let file = SimpleFile::new(name, source);
    let config = Config::default();
    let mut out = String::new();
    for diag in diags {
        if let Err(e) = term::emit_to_string(&mut out, &config, &file, diag) {
            out.push_str(&format!("<failed to render diagnostic: {e}>\n"));
        }
    }
    out
}

/// Prints `diags` on the file `source` (shown as `name`) to stderr, in color
/// if stderr is a terminal.
pub fn eprint(name: &str, source: &str, diags: &[Diagnostic]) {
    // `ColorChoice::Auto` only looks at environment variables such as `TERM`/`NO_COLOR`,
    // so also check that stderr is actually a terminal before emitting color codes.
    let color = if std::io::stderr().is_terminal() {
        ColorChoice::Auto
    } else {
        ColorChoice::Never
    };
    let writer = StandardStream::stderr(color);
    let config = Config::default();
    let file = SimpleFile::new(name, source);
    for diag in diags {
        // Like `eprintln!`, there is nothing better to do if stderr fails.
        let _ = term::emit_to_write_style(&mut writer.lock(), &config, &file, diag);
    }
}
