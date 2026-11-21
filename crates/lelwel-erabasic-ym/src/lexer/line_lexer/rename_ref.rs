use crate::lexer::Token;
use crate::lexer::cursor::Cursor;
use crate::lexer::error::LexerError;

/// Lexes the tail of a rename reference, right after the `[[` token was
/// pushed.
///
/// Everything up to the nearest `]]` is raw text (`Token::RawString`, which
/// may be empty), followed by `Token::RBrak2`. Rename references inside raw
/// strings or string literals are not handled.
///
/// ```text
/// [[foo]]   →  LBrak2, RawString("foo"), RBrak2
/// [[]]      →  LBrak2, RawString(""), RBrak2
/// [[a]]]    →  LBrak2, RawString("a"), RBrak2, RBrak
/// ```
///
/// If there is no closing `]]`, only the `[[` becomes `Token::Error` and the
/// rest of the line is lexed as usual.
pub(in crate::lexer) fn lex_rename_ref(cur: &mut Cursor<'_, '_>) {
    let Some(close) = cur.rest().find("]]") else {
        let lbrak2 = cur.replace_last(Token::Error);
        cur.error(LexerError::UnterminatedRenameRef, lbrak2);
        return;
    };
    // pushed even if empty
    cur.bump_token(Token::RawString, close);
    cur.bump_token(Token::RBrak2, 2);
}
