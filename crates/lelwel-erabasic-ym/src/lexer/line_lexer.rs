//! Lexing the body of one logical line.

pub(super) mod assignment_line;
pub(super) mod macro_line;
pub(super) mod raw_string_line;
pub(super) mod rename_ref;

use std::ops::Range;

use logos::Logos;

use crate::lexer::error::LexerError;
use crate::lexer::token::{LineExtras, Token, ident_len};
use crate::lexer::token_sink::TokenSink;
use crate::lexer::{form, whitespace};
use crate::model::diagnostic::Diagnostic;

use assignment_line::{AssignHead, push_assign_rhs_tail};
use macro_line::push_label_tail;
use raw_string_line::push_raw_string_tail;
use rename_ref::push_rename_ref_tail;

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
    let mut head = AssignHead::LineStart;
    while let Some(result) = lexer.next() {
        let span = lexer.span();

        let prev_head = head;
        let token = match result {
            Ok(token) => token,
            Err(err) => {
                head = AssignHead::NotAssign;
                diags.push(err.into_diagnostic(span.clone()));
                out.push(Token::Error, span);
                continue;
            }
        };
        head = head.next(&token);

        let end = span.end;
        out.push(token, span);
        match token {
            Token::Eq | Token::EqEq if prev_head == AssignHead::AfterTerm => {
                push_assign_rhs_tail(out, lexer.remainder(), end);
                lexer.bump(lexer.remainder().len());
            }
            Token::RawStringCommand => {
                push_raw_string_tail(out, lexer.remainder(), end);
                lexer.bump(lexer.remainder().len());
            }
            Token::LBrak2 => match push_rename_ref_tail(out, lexer.remainder(), end) {
                Some(len) => lexer.bump(len),
                None => {
                    // only `[[` is an error; the rest is lexed as usual
                    let lbrak2 = out.replace_last(Token::Error);
                    diags.push(LexerError::UnterminatedRenameRef.into_diagnostic(lbrak2));
                }
            },
            Token::Dollar => {
                let rest = lexer.remainder();
                let name_len = ident_len(rest); // same as Token::Identifier regex
                if name_len > 0 {
                    out.push(Token::Identifier, end..end + name_len);
                }

                let code_len = rest.find(';').unwrap_or(rest.len());
                push_label_tail(out, &rest[name_len..code_len], end + name_len);
                lexer.bump(code_len);
            }
            Token::FormCommand => {
                // a single leading whitespace (or a line break inside a
                // continuation block) is a separator, not part of the text
                let ws_len = whitespace::separator_len(lexer.remainder());
                whitespace::push_trivia(out, &lexer.remainder()[..ws_len], end);
                lexer.bump(ws_len);
                form::lex_form_line(&mut lexer, out, diags);
            }
            Token::FormStringOpen => {
                form::lex_form_string(&mut lexer, out, diags);
            }
            Token::YenAtOpen => {
                form::lex_yen_at(&mut lexer, out, diags);
            }
            _ => {}
        }
    }
}
