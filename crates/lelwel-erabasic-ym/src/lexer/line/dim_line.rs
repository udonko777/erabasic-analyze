//! The storage specifiers of a `#DIM` / `#DIMS` line.
//!
//! The main lexer reads `SAVEDATA`, `GLOBAL`, ... as ordinary
//! [`Token::Identifier`]s, since they are valid variable names (e.g.
//! `GLOBAL:0 = 1`). Only the words right after `#DIM` are specifiers, as
//! Emuera reads keywords after `#DIM` until the first one that is not a
//! specifier, which is the variable name.

use super::macro_line::ident_len;
use crate::lexer::Token;
use crate::lexer::cursor::Cursor;

/// Lexes the specifiers of a `#DIM` line, right after the `#DIM` token was
/// pushed. Stops before the first word that is not a specifier; the rest of
/// the line is left to the main lexer.
///
/// ```text
/// #DIM SAVEDATA GLOBAL X  →  HashDIM, ␣, SaveDataSpecifier, ␣, GlobalSpecifier, ␣, Identifier("X")
/// ```
pub(super) fn lex_dim_specifiers(cur: &mut Cursor<'_, '_>) {
    loop {
        cur.bump_leading_trivia();
        let len = ident_len(cur.rest());
        let Some(token) = specifier_token(&cur.rest()[..len]) else {
            return;
        };
        cur.bump_token(token, len);
    }
}

/// Returns the specifier token for `word`, if it is a storage specifier.
fn specifier_token(word: &str) -> Option<Token> {
    Some(match word {
        "SAVEDATA" => Token::SaveDataSpecifier,
        "CHARADATA" => Token::CharaDataSpecifier,
        "GLOBAL" => Token::GlobalSpecifier,
        "DYNAMIC" => Token::DynamicSpecifier,
        "STATIC" => Token::StaticSpecifier,
        "CONST" => Token::ConstSpecifier,
        "REF" => Token::RefSpecifier,
        _ => return None,
    })
}
