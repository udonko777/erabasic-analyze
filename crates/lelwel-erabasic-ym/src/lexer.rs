mod cursor;
mod error;
mod form;
mod line_lexer;
mod logical_line;
mod nested;
mod rename_ref;
mod token;
mod token_sink;
mod whitespace;

use crate::model::Span;
use crate::model::diagnostic::Diagnostic;
use line_lexer::lex_line;
use token_sink::TokenSink;

pub use token::{LineExtras, Token};

// TODO: extend tokenization (e.g. check for mismatched parentheses)
pub fn tokenize(source: &str, diags: &mut Vec<Diagnostic<()>>) -> (Vec<Token>, Vec<Span>) {
    let mut out = TokenSink::default();
    for line in logical_line::split(source, diags) {
        if let Some(open) = &line.open {
            open.push_to(&mut out, source);
        }
        let extras = LineExtras {
            at_end_of_input: line.close.is_none() && line.terminator.is_none(),
        };
        lex_line(source, line.body, extras, &mut out, diags);
        if let Some(close) = &line.close {
            close.push_to(&mut out, source);
        }
        if let Some(terminator) = line.terminator {
            out.push(Token::LineTerminator, terminator);
        }
    }

    // lelwel does not allow EOF to be referenced from within the grammar, but
    // this language requires every line (including the last one) to be
    // terminated. If the source does not already end with a LineTerminator,
    // synthesize one right before the implicit EOF so `line_termination` can
    // still match at the end of input.
    if out.last_token() != Some(Token::LineTerminator) {
        let end = source.len();
        out.push(Token::LineTerminator, end..end);
    }

    out.into_parts()
}
