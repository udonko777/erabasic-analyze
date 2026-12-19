//! The semantic predicates of the grammar, called by
//! `ParserCallbacks::predicate_*`.

use super::Parser;
use crate::lexer::Token;

impl Parser<'_> {
    /// `single_line_if`: whether the next line is empty: an optional comment,
    /// possibly after `;!;` / `;#;` markers.
    pub(super) fn next_line_is_empty(&self) -> bool {
        let mut i = 0;
        while matches!(
            self.peek(i),
            Token::NotCommentMarker | Token::DebugCommentMarker
        ) {
            i += 1;
        }
        matches!(self.peek(i), Token::Comment | Token::LineTerminator)
    }

    /// `case_head`: whether the `,` at the current token is followed by
    /// another clause rather than ending the line (a trailing comma, as in
    /// `CASE 1,`).
    pub(super) fn another_case_clause_follows(&self) -> bool {
        !matches!(self.peek(1), Token::Comment | Token::LineTerminator)
    }
}
