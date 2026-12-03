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
/// #DIM SAVEDATA GLOBAL X  →  HashDim, ␣, StorageSpecifier, ␣, StorageSpecifier, ␣, Identifier("X")
/// ```
pub(super) fn lex_dim_specifiers(cur: &mut Cursor<'_, '_>) {
    loop {
        cur.bump_leading_trivia();
        let len = ident_len(cur.rest());
        if !is_specifier(&cur.rest()[..len]) {
            return;
        }
        cur.bump_token(Token::StorageSpecifier, len);
    }
}

/// Whether `word` is a storage specifier.
fn is_specifier(word: &str) -> bool {
    matches!(
        word,
        "SAVEDATA" | "CHARADATA" | "GLOBAL" | "DYNAMIC" | "STATIC" | "CONST" | "REF"
    )
}
