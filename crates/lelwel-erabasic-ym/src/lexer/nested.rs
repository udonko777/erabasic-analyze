//! Constructs that can start anywhere in an expression.
//!
//! Both the line lexer and the expressions embedded in FORM text (`%…%`,
//! `{…}`, `\@ cond ?`) lex with the main lexer and dispatch here after each
//! token, so a construct is handled the same way in both places.

use crate::lexer::Token;
use crate::lexer::cursor::Cursor;
use crate::lexer::form;
use crate::lexer::rename_ref::lex_rename_ref;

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
