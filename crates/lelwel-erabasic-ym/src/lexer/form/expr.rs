//! Expressions embedded in FORM text (`%…%`, `{…}`, `\@ cond ?`).

use super::FormLexer;
use super::terminator::ExprEnd;
use crate::lexer::Token;

impl FormLexer<'_, '_> {
    /// Lexes an embedded expression with the main lexer up to the terminator
    /// of `end`, which is left unconsumed for the caller to close.
    ///
    /// Returns `false` if the end of the line was reached first.
    pub(super) fn expr(&mut self, end: ExprEnd) -> bool {
        let mut depth: i32 = 0;
        loop {
            if self.cur.at_eol() {
                return false;
            }
            let rest = self.cur.rest();
            // Terminators are checked on the raw text so that e.g. `%=` after
            // `%A` is not lexed as a compound assignment operator.
            if end.terminates(rest, depth) {
                return true;
            }

            let Some(token) = self.cur.lex_next() else {
                return false;
            };
            match token {
                Token::LPar => depth += 1,
                Token::RPar => depth -= 1,
                Token::FormStringOpen => self.form_string_rest(),
                Token::YenAtOpen => self.yen_at_rest(),
                _ => {}
            }
        }
    }
}
