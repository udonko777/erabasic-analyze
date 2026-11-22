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
use logical_line::{BraceLine, LineKind};
use token::LineExtras;

pub use token::Token;

// TODO: extend tokenization (e.g. check for mismatched parentheses)
pub fn tokenize(source: &str, diags: &mut Vec<Diagnostic<()>>) -> (Vec<Token>, Vec<Span>) {
    let mut out = TokenSink::default();
    for line in logical_line::split(source, diags) {
        match &line.kind {
            LineKind::Skip { head } => {
                // only whitespace and `;!;` / `;#;`, never the end of input
                lex_line(source, head.clone(), LineExtras::default(), &mut out, diags);
                out.push(Token::SkipRegion, line.body);
                if let Some(terminator) = line.terminator {
                    out.push(Token::LineTerminator, terminator);
                }
                continue;
            }
            LineKind::Plain => {}
            LineKind::Stray(brace) => push_brace_line(&mut out, source, brace, Token::Error),
            LineKind::Block { open, .. } => {
                push_brace_line(&mut out, source, open, Token::ContinuationOpen);
            }
        }
        // a block body ends before its `}` line, never at the end of input
        let is_block = matches!(line.kind, LineKind::Block { .. });
        let extras = LineExtras {
            at_end_of_input: !is_block && line.terminator.is_none(),
        };
        lex_line(source, line.body, extras, &mut out, diags);
        if let LineKind::Block { close, .. } = &line.kind {
            push_brace_line(&mut out, source, close, Token::ContinuationClose);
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

    debug_assert_eq!(
        out.end(),
        source.len(),
        "tokens do not cover the whole source"
    );
    out.into_parts()
}

/// Pushes the tokens of a `{` / `}` line: whitespace, the brace as `token`,
/// and any characters after it as [`Token::Error`].
fn push_brace_line(out: &mut TokenSink, source: &str, line: &BraceLine, token: Token) {
    out.push_trivia(&source[line.lead.clone()], line.lead.start);
    out.push(token, line.brace.clone());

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
