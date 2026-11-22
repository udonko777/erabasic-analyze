//! `\@ cond ? true # false \@`.

use super::FormLexer;
use super::terminator::{ExprEnd, FormEnd, FormStop};
use crate::lexer::Token;
use crate::lexer::error::LexerError;

impl FormLexer<'_, '_> {
    /// The rest of `\@ cond ? true # false \@`. Must be called right after
    /// `\@` was consumed.
    pub(super) fn yen_at_rest(&mut self) {
        let open_start = self.cur.pos() - "\\@".len();

        // condition
        if !self.expr(ExprEnd::Question) {
            self.unterminated(
                Token::YenAtQuest,
                LexerError::MissingYenAtQuestion,
                open_start,
            );
            self.cur.synthetic(Token::YenAtClose);
            return;
        }
        self.cur.bump_token(Token::YenAtQuest, 1);

        // true branch
        match self.form(FormEnd::Sharp) {
            FormStop::Sharp => self.cur.bump_token(Token::YenAtSharp, 1),
            FormStop::YenAt => {
                // `\@ cond ? true \@`: Emuera accepts it with a warning, and
                // the false branch evaluates to "".
                let at = self.cur.pos();
                self.cur.error(LexerError::MissingYenAtSharp, at..at + 2);
                self.cur.bump_token(Token::YenAtClose, 2);
                return;
            }
            _ => {
                self.unterminated(Token::YenAtClose, LexerError::UnterminatedYenAt, open_start);
                return;
            }
        }

        // false branch
        let found = self.form(FormEnd::YenAt) == FormStop::YenAt;
        self.close(
            found,
            Token::YenAtClose,
            2,
            LexerError::UnterminatedYenAt,
            open_start,
        );
    }
}
