//! Constructs that can start anywhere in an expression.
//!
//! Both the line lexer and the expressions embedded in FORM text (`%…%`,
//! `{…}`, `\@ cond ?`) lex with the main lexer and dispatch here after each
//! token, so a construct is handled the same way in both places.

use crate::lexer::Token;
use crate::lexer::cursor::Cursor;
use crate::lexer::form;

/// Lexes the rest of the construct opened by `token`, right after `token`
/// was pushed. Does nothing if `token` does not open one.
pub(super) fn lex_nested(cur: &mut Cursor<'_, '_>, token: Token) {
    match token {
        Token::LBrak2 => lex_rename_ref(cur),
        Token::FormStringOpen => form::lex_form_string(cur),
        Token::YenAtOpen => form::lex_yen_at(cur),
        _ => {}
    }
}

/// Lexes the tail of a rename reference, right after the `[[` token was
/// pushed.
///
/// Everything up to the nearest `]]` is raw text (`Token::RawString`, which
/// may be empty), followed by `Token::RBrak2`. Rename references inside raw
/// strings, string literals or literal FORM text are not handled.
///
/// ```text
/// [[foo]]   →  LBrak2, RawString("foo"), RBrak2
/// [[]]      →  LBrak2, RawString(""), RBrak2
/// [[a]]]    →  LBrak2, RawString("a"), RBrak2, RBrak
/// ```
///
/// A `[[` without a closing `]]` never gets here: the logos callback of
/// [`Token::LBrak2`] already turns it into `Token::Error`, and the rest of the
/// line is lexed as usual.
fn lex_rename_ref(cur: &mut Cursor<'_, '_>) {
    let close = cur
        .rest()
        .find("]]")
        .expect("`[[` is only lexed as `LBrak2` if `]]` follows");
    // pushed even if empty
    cur.bump_token(Token::RawString, close);
    cur.bump_token(Token::RBrak2, 2);
}
