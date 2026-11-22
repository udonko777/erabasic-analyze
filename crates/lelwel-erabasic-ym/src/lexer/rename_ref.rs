use crate::lexer::Token;
use crate::lexer::cursor::Cursor;

/// Lexes the tail of a rename reference, right after the `[[` token was
/// pushed. Called wherever an expression is lexed, including the expressions
/// embedded in FORM text.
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
pub(in crate::lexer) fn lex_rename_ref(cur: &mut Cursor<'_, '_>) {
    let close = cur
        .rest()
        .find("]]")
        .expect("`[[` is only lexed as `LBrak2` if `]]` follows");
    // pushed even if empty
    cur.bump_token(Token::RawString, close);
    cur.bump_token(Token::RBrak2, 2);
}
