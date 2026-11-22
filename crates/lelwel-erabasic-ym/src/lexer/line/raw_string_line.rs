use crate::lexer::Token;
use crate::lexer::cursor::Cursor;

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
/// `Token::RawString` is always pushed, even when it is empty (e.g. a bare
/// `PRINTL` outputs only a line break). Whether a command accepts an empty
/// argument is checked by semantic analysis, not here.
///
/// ```text
/// PRINT␣␣foo  →  RawStringCommand, Whitespace("␣"), RawString("␣foo")
/// PRINT␣foo   →  RawStringCommand, Whitespace("␣"), RawString("foo")
/// PRINT␣      →  RawStringCommand, Whitespace("␣"), RawString("")
/// PRINT       →  RawStringCommand, RawString("")
/// ```
pub(super) fn lex_raw_string(cur: &mut Cursor<'_, '_>) {
    cur.bump_separator();
    cur.bump_token(Token::RawString, cur.rest().len());
}
