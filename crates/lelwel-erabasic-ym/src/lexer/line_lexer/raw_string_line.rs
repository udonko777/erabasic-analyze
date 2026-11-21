use crate::lexer::Token;
use crate::lexer::cursor::Cursor;
use crate::lexer::whitespace;

/// Lexes the tail of a raw-string command line, right after the
/// `RawStringCommand` token was pushed.
///
/// Everything after the command up to the end of the logical line is raw text
/// and is not tokenized further. Only a *single* leading inline whitespace
/// character is split off as the separator (`Token::Whitespace`); any further
/// whitespace is part of the string and stays in `Token::RawString`. Inside a
/// line continuation block, a line break may also be the separator
/// (`Token::ContinuationBreak`), and the raw text may span physical lines.
///
/// ```text
/// PRINT␣␣foo   →  RawStringCommand, Whitespace("␣"), RawString("␣foo")
/// PRINT␣foo   →  RawStringCommand, Whitespace("␣"), RawString("foo")
/// PRINT      →  RawStringCommand
/// ```
pub(in crate::lexer) fn lex_raw_string(cur: &mut Cursor<'_, '_>) {
    cur.bump_trivia(whitespace::separator_len(cur.rest()));
    if !cur.at_eol() {
        cur.bump_token(Token::RawString, cur.rest().len());
    }
}
