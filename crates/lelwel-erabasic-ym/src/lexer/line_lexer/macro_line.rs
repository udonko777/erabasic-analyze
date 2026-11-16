use crate::lexer::continuation;
use crate::lexer::{Token, TokenSink};

pub fn push_label_tail(out: &mut TokenSink, code: &str, start: usize) {
    let trimmed = code.trim_start_matches(continuation::is_trivia);
    let lead = code.len() - trimmed.len();
    let body = trimmed.trim_end_matches(continuation::is_trivia);

    let body_start = start + lead;
    let body_end = body_start + body.len();

    continuation::push_trivia(out, &code[..lead], start);
    if !body.is_empty() {
        out.push(Token::LabelTrailing, body_start..body_end);
    }
    continuation::push_trivia(out, &code[lead + body.len()..], body_end);
}
