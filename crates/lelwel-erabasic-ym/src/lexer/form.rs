//! Lexers for FORM strings and the expressions embedded in them.
//!
//! This mirrors Emuera's `LexicalAnalyzer.AnalyseFormattedString` /
//! `Analyse` / `AnalyseYenAt`, which call each other recursively and take an
//! "end with" parameter that decides which character terminates the current
//! context. Here they are the methods `FormLexer::form`, `FormLexer::expr`
//! and `FormLexer::yen_at_rest`:
//!
//! - `form` ([`text`]) scans FORM text (`PRINTFORM` arguments, `@"…"` bodies
//!   and the branches of `\@…\@`). Which characters are terminators depends
//!   on [`FormEnd`] (e.g. `"` only ends a `@"…"` body, `#` only ends the true
//!   branch of `\@…\@`).
//! - `expr` ([`expr`]) lexes an ordinary expression with the main [`Token`]
//!   lexer until an `ExprEnd` terminator. `%` and `?` only terminate at
//!   parenthesis depth 0, so `%(A % B)%` and `\@ (A ? 1 # 2) ? … \@` work as
//!   in Emuera.
//! - `yen_at_rest` ([`yen_at`]) lexes the condition and both branches of
//!   `\@ cond ? … # … \@`.
//! - [`lex_form_string`] and [`lex_yen_at`] are entered from an expression
//!   after the main lexer produced [`Token::FormStringOpen`] /
//!   [`Token::YenAtOpen`].
//!
//! None of these consume a line terminator. When they reach the end of the
//! line before the expected terminator, they report a diagnostic and push a
//! zero-width closing token, so the parser sees a balanced construct. Inside
//! a line continuation block, "the line" is the logical line, so FORM text
//! and embedded expressions may span physical lines.
//!
//! Submodules:
//!
//! - [`terminator`]: the "end with" kinds and what starts a special construct.
//! - [`text`]: FORM text, `%…%` / `{…}` and `@"…"`.
//! - [`yen_at`]: `\@ cond ? … # … \@`.
//! - [`expr`]: embedded expressions.

mod expr;
mod terminator;
mod text;
mod yen_at;

use std::ops::Range;

use logos::Lexer;

use crate::lexer::continuation;
use crate::lexer::error::LexerError;
use crate::lexer::{Token, TokenSink};
use crate::model::diagnostic::Diagnostic;

pub use terminator::FormEnd;
use terminator::FormStop;

// ---------------------------------------------------------------------------
// Entry points
// ---------------------------------------------------------------------------

/// Lexes a whole FORM line (e.g. the argument of `PRINTFORM`) up to, but not
/// including, the line terminator.
pub fn lex_form_line(
    lex: &mut Lexer<'_, Token>,
    out: &mut TokenSink,
    diags: &mut Vec<Diagnostic<()>>,
) {
    let stop = FormLexer { lex, out, diags }.form(FormEnd::Eol);
    debug_assert_eq!(stop, FormStop::Eol);
}

/// Lexes the rest of `@"…"` right after [`Token::FormStringOpen`] was pushed.
pub fn lex_form_string(
    lex: &mut Lexer<'_, Token>,
    out: &mut TokenSink,
    diags: &mut Vec<Diagnostic<()>>,
) {
    FormLexer { lex, out, diags }.form_string_rest();
}

/// Lexes the rest of `\@ cond ? true # false \@` right after
/// [`Token::YenAtOpen`] was pushed.
pub fn lex_yen_at(
    lex: &mut Lexer<'_, Token>,
    out: &mut TokenSink,
    diags: &mut Vec<Diagnostic<()>>,
) {
    FormLexer { lex, out, diags }.yen_at_rest();
}

// ---------------------------------------------------------------------------
// Lexer state and primitives
// ---------------------------------------------------------------------------

/// Shared state of the FORM lexers. Its methods are split across the
/// submodules; this module only holds the primitives they build on.
struct FormLexer<'a, 's> {
    lex: &'a mut Lexer<'s, Token>,
    out: &'a mut TokenSink,
    diags: &'a mut Vec<Diagnostic<()>>,
}

impl FormLexer<'_, '_> {
    /// Absolute offset of the next character to be lexed.
    fn pos(&self) -> usize {
        self.lex.span().end
    }

    /// Whether the lexer is at the end of the logical line.
    fn at_eol(&self) -> bool {
        continuation::is_at_logical_line_end(self.lex)
    }

    /// Whether the lexer is inside a line continuation block, where line
    /// breaks are part of the logical line.
    fn in_continuation(&self) -> bool {
        self.lex.extras.block_end.is_some()
    }

    fn error(&mut self, err: LexerError, span: Range<usize>) {
        self.diags.push(err.into_diagnostic(span));
    }

    /// Pushes `token` covering the next `len` bytes and consumes them.
    fn bump_token(&mut self, token: Token, len: usize) {
        let start = self.pos();
        self.out.push(token, start..start + len);
        self.lex.bump(len);
    }

    /// Pushes a zero-width `token` at the current position.
    fn synthetic(&mut self, token: Token) {
        let at = self.pos();
        self.out.push(token, at..at);
    }

    /// Emits the literal text from `start` to the current position, if any.
    fn flush_text(&mut self, start: usize) {
        let end = self.pos();
        if end > start {
            self.out.push(Token::RawString, start..end);
        }
    }

    /// Closes a construct opened at `open_start`: if its terminator was
    /// `found`, consumes it (`len` bytes) as `token`; otherwise recovers.
    fn close(&mut self, found: bool, token: Token, len: usize, err: LexerError, open_start: usize) {
        if found {
            self.bump_token(token, len);
        } else {
            self.unterminated(token, err, open_start);
        }
    }

    /// Reports `err` for the construct opened at `open_start` and pushes a
    /// zero-width `token` so the parser still sees it closed.
    fn unterminated(&mut self, token: Token, err: LexerError, open_start: usize) {
        self.error(err, open_start..self.pos());
        self.synthetic(token);
    }
}
