use crate::lexer::Token;
use crate::lexer::cursor::Cursor;
use crate::lexer::whitespace;

/// Lexes the tail of a label line, right after the `$` token was pushed.
///
/// The label name becomes a `Token::Identifier`, and the rest up to a `;`
/// comment becomes a single `Token::LabelTrailing` with the surrounding
/// whitespace split off as trivia. The comment is left to the main lexer.
pub(super) fn lex_label(cur: &mut Cursor<'_, '_>) {
    let name_len = ident_len(cur.rest()); // same as Token::Identifier regex
    if name_len > 0 {
        cur.bump_token(Token::Identifier, name_len);
    }

    let rest = cur.rest();
    let code = &rest[..rest.find(';').unwrap_or(rest.len())];
    let lead = whitespace::trivia_len(code);
    let body_end = code.trim_end_matches(whitespace::is_trivia).len().max(lead);

    cur.bump_trivia(lead);
    if lead < body_end {
        cur.bump_token(Token::LabelTrailing, body_end - lead);
    }
    cur.bump_trivia(code.len() - body_end);
}

fn is_ident_start(c: char) -> bool {
    !c.is_whitespace() && (!c.is_ascii_punctuation() || c == '_' || c == '`') && !c.is_ascii_digit()
}

fn is_ident_continue(c: char) -> bool {
    !c.is_whitespace() && (!c.is_ascii_punctuation() || c == '_' || c == '`')
}

/// Length of the identifier at the start of `s`, matching the
/// [`Token::Identifier`] regex. `0` if `s` does not start with one.
pub(super) fn ident_len(s: &str) -> usize {
    let mut chars = s.char_indices();

    let Some((_, first)) = chars.next() else {
        return 0;
    };

    if !is_ident_start(first) {
        return 0;
    }

    chars
        .find(|&(_, c)| !is_ident_continue(c))
        .map_or(s.len(), |(i, _)| i)
}
