//! The label of a GOTO-family command (`GOTO`, `TRYGOTO`, `TRYCGOTO`).
//!
//! A label may share its name with a keyword, e.g. `$LOOP` / `GOTO LOOP`.
//! The main lexer would read such a name as the keyword token, so the word
//! right after the command is lexed as an [`Token::Identifier`] here, as
//! Emuera reads it as a label name.

use super::macro_line::ident_len;
use crate::lexer::Token;
use crate::lexer::cursor::Cursor;

/// Lexes the label of a GOTO-family command, right after the
/// [`Token::GotoCommand`] token was pushed. The rest of the line is left to
/// the main lexer.
///
/// ```text
/// GOTO LOOP  →  GotoCommand, ␣, Identifier("LOOP")
/// ```
pub(super) fn lex_goto_label(cur: &mut Cursor<'_, '_>) {
    cur.bump_leading_trivia();
    let len = ident_len(cur.rest());
    if len > 0 {
        cur.bump_token(Token::Identifier, len);
    }
}
