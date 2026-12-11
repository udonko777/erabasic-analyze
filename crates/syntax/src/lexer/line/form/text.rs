//! FORM text: literal text, `%…%` / `{…}`, triple sigils and `@"…"`.

use super::FormLexer;
use super::terminator::{ExprEnd, FormEnd, FormSpecial, FormStop};
use crate::lexer::Token;
use crate::lexer::error::LexerError;

impl FormLexer<'_, '_> {
    /// Scans FORM text until a terminator of `end` (not consumed) or the end
    /// of the line.
    ///
    /// Literal text is emitted as [`Token::RawString`] with escapes left
    /// as-is; decoding them (and trimming the `\@` branches) is up to later
    /// stages.
    pub(super) fn form(&mut self, end: FormEnd) -> FormStop {
        let mut text_start = self.cur.pos();
        loop {
            let rest = self.cur.rest();
            if let Some(stop) = end.stop_at(rest) {
                self.flush_text(text_start);
                return stop;
            }

            let Some(special) = FormSpecial::at(rest) else {
                self.bump_literal(rest);
                continue;
            };

            self.flush_text(text_start);
            match special {
                FormSpecial::Percent => self.embedded_expr(
                    Token::FormPercentOpen,
                    ExprEnd::Percent,
                    LexerError::UnterminatedFormPercent,
                ),
                FormSpecial::Brace => self.embedded_expr(
                    Token::FormBraceOpen,
                    ExprEnd::RBrace,
                    LexerError::UnterminatedFormBrace,
                ),
                FormSpecial::YenAt => {
                    self.cur.bump_token(Token::YenAtOpen, 2);
                    self.yen_at_rest();
                }
                FormSpecial::TripleSigil => self.cur.bump_token(Token::FormTripleSigil, 3),
            }
            text_start = self.cur.pos();
        }
    }

    /// Consumes one literal character of FORM text. An escape is consumed
    /// together with the escaped character, so e.g. `\%` stays literal.
    fn bump_literal(&mut self, rest: &str) {
        let mut chars = rest.chars();
        let len = match chars.next() {
            Some('\\') => match chars.next() {
                // a line break can only be inside a continuation block, where
                // it is joined as a space
                Some(escaped) => 1 + escaped.len_utf8(),
                None => {
                    // keep the lone `\` as text to avoid cascading parse errors
                    let at = self.cur.pos();
                    self.cur
                        .error(LexerError::MissingCharacterAfterEscape, at..at + 1);
                    1
                }
            },
            Some(c) => c.len_utf8(),
            None => unreachable!("end of the line is handled by `FormEnd::stop_at`"),
        };
        self.cur.skip_untracked(len);
    }

    /// `%expr%` or `{expr}`, starting at the opening character.
    fn embedded_expr(&mut self, open: Token, end: ExprEnd, err: LexerError) {
        let open_start = self.cur.pos();
        self.cur.bump_token(open, 1);
        let found = self.expr(end);
        self.close(found, end.close_token(), 1, err, open_start);
    }

    /// The rest of `@"…"`. Must be called right after `@"` was consumed.
    pub(super) fn form_string_rest(&mut self) {
        let open_start = self.cur.pos() - "@\"".len();
        let found = self.form(FormEnd::DoubleQuote) == FormStop::DoubleQuote;
        self.close(
            found,
            Token::FormStringClose,
            1,
            LexerError::UnterminatedFormString,
            open_start,
        );
    }
}
