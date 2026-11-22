//! Lexing the body of one logical line.

mod assignment_line;
mod form;
mod macro_line;
mod nested;
mod print_v_line;
mod raw_string_line;

use std::ops::Range;

use logos::Logos;

use crate::lexer::cursor::{Cursor, TokenSink};
use crate::lexer::token::{LineExtras, Token};
use crate::model::diagnostic::Diagnostic;

use assignment_line::{AssignHead, lex_assign_rhs};
use macro_line::lex_label;
use print_v_line::lex_print_v;
use raw_string_line::lex_raw_string;

/// Lexes the body of one logical line.
///
/// The lexer input is cut off at the end of the body, so everything that
/// scans "to the end of the line" just takes the rest of the input. Spans
/// stay offsets into `source`, since the input starts at the start of
/// `source`.
pub(super) fn lex_line(
    source: &str,
    body: Range<usize>,
    extras: LineExtras,
    out: &mut TokenSink,
    diags: &mut Vec<Diagnostic<()>>,
) {
    let mut lexer = Token::lexer_with_extras(&source[..body.end], extras);
    lexer.bump(body.start);
    let mut cur = Cursor::new(&mut lexer, out, diags);
    let mut head = AssignHead::LineStart;
    while let Some(token) = cur.lex_next() {
        // only a lexer error produces `Token::Error`
        if token == Token::Error {
            head = AssignHead::NotAssign;
            continue;
        }
        let prev_head = head;
        head = head.next(&token);

        match token {
            Token::Eq | Token::EqEq if prev_head.is_after_term() => {
                lex_assign_rhs(&mut cur);
            }
            Token::RawStringCommand => lex_raw_string(&mut cur),
            Token::SQuoteLiteralCommand => lex_print_v(&mut cur),
            Token::Dollar => lex_label(&mut cur),
            Token::FormCommand => {
                // a single leading whitespace (or a line break inside a
                // continuation block) is a separator, not part of the text
                cur.bump_separator();
                form::lex_form_line(&mut cur);
            }
            Token::CallFormCommand => {
                cur.bump_separator();
                form::lex_call_form_name(&mut cur);
            }
            _ => nested::lex_nested(&mut cur, token),
        }
    }
    debug_assert_eq!(out.end(), body.end, "tokens do not cover the line body");
}
