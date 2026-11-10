//! Expressions embedded in FORM text (`%…%`, `{…}`, `\@ cond ?`).

use super::FormLexer;
use super::terminator::{ExprEnd, at_eol};
use crate::lexer::Token;

impl FormLexer<'_, '_> {
    /// Lexes an embedded expression with the main lexer up to the terminator
    /// of `end`, which is left unconsumed for the caller to close.
    ///
    /// Returns `false` if the end of the line was reached first.
    pub(super) fn expr(&mut self, end: ExprEnd) -> bool {
        let mut depth: i32 = 0;
        loop {
            let rest = self.lex.remainder();
            if at_eol(rest) {
                return false;
            }
            // Terminators are checked on the raw text so that e.g. `%=` after
            // `%A` is not lexed as a compound assignment operator.
            if end.terminates(rest, depth) {
                return true;
            }

            let Some(res) = self.lex.next() else {
                return false;
            };
            let span = self.lex.span();
            let token = res.unwrap_or_else(|err| {
                self.error(err, span.clone());
                Token::Error
            });
            self.out.push(token, span);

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
