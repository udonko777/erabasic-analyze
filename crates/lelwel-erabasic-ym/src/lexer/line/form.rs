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

use crate::lexer::Token;
use crate::lexer::cursor::Cursor;
use crate::lexer::error::LexerError;

use terminator::FormEnd;
use terminator::FormStop;

// ---------------------------------------------------------------------------
// Entry points
// ---------------------------------------------------------------------------

/// Lexes the argument of a FORM command (e.g. `PRINTFORM`) up to, but not
/// including, the line terminator, right after the `FormCommand` token was
/// pushed.
///
/// A single leading whitespace character (or a line break inside a
/// continuation block) is a separator, not part of the text.
pub(super) fn lex_form_line(cur: &mut Cursor<'_, '_>) {
    cur.bump_separator();
    let stop = FormLexer::new(cur).form(FormEnd::Eol);
    debug_assert_eq!(stop, FormStop::Eol);
}

/// Lexes the function name of a CALLFORM-family command up to, but not
/// including, `(`, `[`, `,`, `;` or the line terminator, right after the
/// `CallFormCommand` token was pushed. The rest of the line is left to the
/// main lexer.
///
/// The separator after the command is split off as in [`lex_form_line`].
pub(super) fn lex_call_form_name(cur: &mut Cursor<'_, '_>) {
    cur.bump_separator();
    let stop = FormLexer::new(cur).form(FormEnd::CallName);
    debug_assert!(matches!(stop, FormStop::Eol | FormStop::CallName));
}

/// Lexes the arguments of `RETURNFORM`, FORM texts separated by `,`, up to,
/// but not including, the line terminator, right after the `ReturnForm`
/// token was pushed. As with [`lex_form_line`], `;` is literal text.
///
/// The separator after the command is split off as in [`lex_form_line`].
pub(super) fn lex_form_args(cur: &mut Cursor<'_, '_>) {
    cur.bump_separator();
    let mut form = FormLexer::new(cur);
    while form.form(FormEnd::Comma) == FormStop::Comma {
        form.cur.bump_token(Token::Comma, 1);
    }
}

/// Lexes the rest of `@"…"` right after [`Token::FormStringOpen`] was pushed.
pub(super) fn lex_form_string(cur: &mut Cursor<'_, '_>) {
    FormLexer::new(cur).form_string_rest();
}

/// Lexes the rest of `\@ cond ? true # false \@` right after
/// [`Token::YenAtOpen`] was pushed.
pub(super) fn lex_yen_at(cur: &mut Cursor<'_, '_>) {
    FormLexer::new(cur).yen_at_rest();
}

// ---------------------------------------------------------------------------
// Lexer state and primitives
// ---------------------------------------------------------------------------

/// The FORM lexers: a [`Cursor`] plus the helpers shared by FORM text and
/// its embedded constructs. Their methods are split across the submodules;
/// this module only holds the primitives they build on.
struct FormLexer<'a, 's> {
    cur: Cursor<'a, 's>,
}

impl<'a, 's> FormLexer<'a, 's> {
    fn new(cur: &'a mut Cursor<'_, 's>) -> Self {
        Self {
            cur: cur.reborrow(),
        }
    }
}

impl FormLexer<'_, '_> {
    /// Emits the literal text from `start` to the current position, if any.
    fn flush_text(&mut self, start: usize) {
        if self.cur.pos() > start {
            self.cur.push_since(start, Token::RawString);
        }
    }

    /// Closes a construct opened at `open_start`: if its terminator was
    /// `found`, consumes it (`len` bytes) as `token`; otherwise recovers.
    fn close(&mut self, found: bool, token: Token, len: usize, err: LexerError, open_start: usize) {
        if found {
            self.cur.bump_token(token, len);
        } else {
            self.unterminated(token, err, open_start);
        }
    }

    /// Reports `err` for the construct opened at `open_start` and pushes a
    /// zero-width `token` so the parser still sees it closed.
    fn unterminated(&mut self, token: Token, err: LexerError, open_start: usize) {
        let span = open_start..self.cur.pos();
        self.cur.error(err, span);
        self.cur.synthetic(token);
    }
}
