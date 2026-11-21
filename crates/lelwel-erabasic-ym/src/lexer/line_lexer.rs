//! Lexing the body of one logical line.

pub(super) mod assignment_line;
pub(super) mod macro_line;
pub(super) mod raw_string_line;
pub(super) mod rename_ref;

use std::ops::Range;

use logos::Logos;

use crate::lexer::cursor::Cursor;
use crate::lexer::token::{LineExtras, Token};
use crate::lexer::token_sink::TokenSink;
use crate::lexer::{form, whitespace};
use crate::model::diagnostic::Diagnostic;

use assignment_line::{AssignHead, lex_assign_rhs};
use macro_line::lex_label;
use raw_string_line::lex_raw_string;
use rename_ref::lex_rename_ref;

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
            Token::Eq | Token::EqEq if prev_head == AssignHead::AfterTerm => {
                lex_assign_rhs(&mut cur);
            }
            Token::RawStringCommand => lex_raw_string(&mut cur),
            Token::LBrak2 => lex_rename_ref(&mut cur),
            Token::Dollar => lex_label(&mut cur),
            Token::FormCommand => {
                // a single leading whitespace (or a line break inside a
                // continuation block) is a separator, not part of the text
                let ws_len = whitespace::separator_len(cur.rest());
                cur.bump_trivia(ws_len);
                form::lex_form_line(&mut cur);
            }
            Token::FormStringOpen => form::lex_form_string(&mut cur),
            Token::YenAtOpen => form::lex_yen_at(&mut cur),
            _ => {}
        }
    }
}
