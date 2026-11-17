use crate::lexer::whitespace;
use crate::lexer::{Token, TokenSink};

pub(in crate::lexer) fn push_label_tail(out: &mut TokenSink, code: &str, start: usize) {
    let trimmed = code.trim_start_matches(whitespace::is_trivia);
    let lead = code.len() - trimmed.len();
    let body = trimmed.trim_end_matches(whitespace::is_trivia);

    let body_start = start + lead;
    let body_end = body_start + body.len();

    whitespace::push_trivia(out, &code[..lead], start);
    if !body.is_empty() {
        out.push(Token::LabelTrailing, body_start..body_end);
    }
    whitespace::push_trivia(out, &code[lead + body.len()..], body_end);
}
