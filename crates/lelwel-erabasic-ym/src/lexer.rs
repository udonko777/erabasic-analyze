mod cursor;
mod error;
mod line;
mod logical_line;
mod token;
mod whitespace;

use crate::model::Span;
use crate::model::diagnostic::Diagnostic;
use cursor::TokenSink;
use line::lex_line;
use logical_line::BraceLine;
use token::LineExtras;

pub use token::Token;

// TODO: extend tokenization (e.g. check for mismatched parentheses)
pub fn tokenize(source: &str, diags: &mut Vec<Diagnostic<()>>) -> (Vec<Token>, Vec<Span>) {
    let mut out = TokenSink::default();
    for line in logical_line::split(source, diags) {
        if let Some(open) = &line.open {
            push_brace_line(&mut out, source, open);
        }
        let extras = LineExtras {
            at_end_of_input: line.close.is_none() && line.terminator.is_none(),
        };
        lex_line(source, line.body, extras, &mut out, diags);
        if let Some(close) = &line.close {
            push_brace_line(&mut out, source, close);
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

/// Pushes the tokens of a `{` / `}` line: whitespace, the brace, and any
/// characters after it as [`Token::Error`].
fn push_brace_line(out: &mut TokenSink, source: &str, line: &BraceLine) {
    out.push_trivia(&source[line.lead.clone()], line.lead.start);
    out.push(line.token, line.brace.clone());

    let junk = logical_line::trim(source, line.trailing.clone());
    out.push_trivia(
        &source[line.trailing.start..junk.start],
        line.trailing.start,
    );
    if !junk.is_empty() {
        out.push(Token::Error, junk.clone());
    }
    out.push_trivia(&source[junk.end..line.trailing.end], junk.end);
}
