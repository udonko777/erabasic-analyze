//! Lexing the body of one logical line.

mod assignment_line;
mod command;
mod dim_line;
mod form;
mod goto_line;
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
    loop {
        let next = if head == AssignHead::LineStart {
            cur.lex_next_as(classify_statement_head)
        } else {
            cur.lex_next()
        };
        let Some(token) = next else { break };
        match token {
            Token::Eq | Token::EqEq if head.is_after_term() => {
                lex_assign_rhs(&mut cur);
            }
            _ if head == AssignHead::LineStart => lex_statement_head(&mut cur, token),
            _ => nested::lex_nested(&mut cur, token),
        }
        head = head.next(&token);
    }
    debug_assert_eq!(out.end(), body.end, "tokens do not cover the line body");
}

/// The kind of a token lexed at the start of a statement: an identifier
/// naming a command that switches the lexer mode becomes that command
/// (see [`command`]).
fn classify_statement_head(token: Token, text: &str) -> Token {
    match token {
        Token::Identifier => command::command_token(text).unwrap_or(token),
        _ => token,
    }
}

/// Lexes the rest of the construct opened by `token`, the first token of a
/// statement, right after `token` was pushed.
///
/// The command tokens only come from [`classify_statement_head`]; elsewhere
/// their names are plain identifiers, so e.g. `ENCODETOUNI(S, 0)` inside an
/// expression is a function call.
fn lex_statement_head(cur: &mut Cursor<'_, '_>, token: Token) {
    match token {
        Token::RawStringCommand => lex_raw_string(cur),
        Token::SQuoteLiteralCommand => lex_print_v(cur),
        Token::Dollar => lex_label(cur),
        Token::FormCommand => form::lex_form_line(cur),
        Token::CallFormCommand => form::lex_call_form_name(cur),
        Token::ReturnForm => form::lex_form_args(cur),
        Token::GotoCommand => goto_line::lex_goto_label(cur),
        Token::HashDim => dim_line::lex_dim_specifiers(cur),
        _ => nested::lex_nested(cur, token),
    }
}
