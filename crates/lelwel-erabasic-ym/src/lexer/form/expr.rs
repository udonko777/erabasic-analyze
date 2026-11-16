//! Expressions embedded in FORM text (`%…%`, `{…}`, `\@ cond ?`).

use super::FormLexer;
use super::terminator::ExprEnd;
use crate::lexer::Token;
use crate::lexer::continuation::line_break_token;

impl FormLexer<'_, '_> {
    /// Lexes an embedded expression with the main lexer up to the terminator
    /// of `end`, which is left unconsumed for the caller to close.
    ///
    /// Returns `false` if the end of the line was reached first.
    pub(super) fn expr(&mut self, end: ExprEnd) -> bool {
        let mut depth: i32 = 0;
        loop {
            if self.at_eol() {
                return false;
            }
            let rest = self.lex.remainder();
            // Terminators are checked on the raw text so that e.g. `%=` after
            // `%A` is not lexed as a compound assignment operator.
            if end.terminates(rest, depth) {
                return true;
            }

            let Some(res) = self.lex.next() else {
                return false;
            };
            let span = self.lex.span();
            let token = match res {
                Ok(Token::LineTerminator) => line_break_token(self.lex, span.end),
                Ok(token) => token,
                Err(err) => {
                    self.error(err, span.clone());
                    Token::Error
                }
            };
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
