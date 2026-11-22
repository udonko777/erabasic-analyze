use super::nested;
use crate::lexer::Token;
use crate::lexer::cursor::Cursor;
use crate::lexer::error::LexerError;

/// Lexes the arguments of a PRINTV-family command, right after the
/// `SQuoteLiteralCommand` token was pushed.
///
/// The arguments are lexed as ordinary expressions, except that a `'`
/// starts a [`Token::SQuoteLiteral`] that runs up to (not including) the
/// next `,` or the end of the logical line. This mirrors Emuera's
/// `LexAnalyzeFlag.AnalyzePrintV`: the check happens at the lexical level,
/// so it applies anywhere in the arguments (even inside parentheses), and
/// `(`, `)`, `'`, `"` and `;` inside the literal are plain text. No closing
/// `'` is needed; one that is written is part of the text. A `\` escapes
/// the next character, so `\,` puts a `,` into the literal.
///
/// ```text
/// PRINTV 'LV,A,'(   →  SQuoteLiteralCommand, Whitespace, SQuoteLiteral("'LV"),
///                       Comma, Identifier("A"), Comma, SQuoteLiteral("'(")
/// PRINTV 'a\,b       →  SQuoteLiteralCommand, Whitespace, SQuoteLiteral("'a\,b")
/// ```
pub(super) fn lex_print_v(cur: &mut Cursor<'_, '_>) {
    loop {
        if cur.rest().starts_with('\'') {
            lex_squote_literal(cur);
            continue;
        }
        match cur.lex_next() {
            None => break,
            Some(Token::Error) => {}
            Some(token) => nested::lex_nested(cur, token),
        }
    }
}

/// Lexes `'…` up to the next unescaped `,` or the end of the logical line.
fn lex_squote_literal(cur: &mut Cursor<'_, '_>) {
    let rest = cur.rest();
    let mut chars = rest.char_indices().skip(1);
    let mut len = rest.len();
    let mut missing_escape = false;
    while let Some((i, c)) = chars.next() {
        match c {
            ',' => {
                len = i;
                break;
            }
            '\\' if chars.next().is_none() => missing_escape = true,
            _ => {}
        }
    }
    let start = cur.pos();
    cur.bump_token(Token::SQuoteLiteral, len);
    if missing_escape {
        cur.error(LexerError::MissingCharacterAfterEscape, start..start + len);
    }
}
