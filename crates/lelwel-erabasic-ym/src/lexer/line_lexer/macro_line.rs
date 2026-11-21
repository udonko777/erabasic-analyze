use crate::lexer::whitespace;
use crate::lexer::{Token, TokenSink};

pub(in crate::lexer) fn push_label_tail(out: &mut TokenSink, code: &str, start: usize) {
    let lead = whitespace::trivia_len(code);
    let body_end = code.trim_end_matches(whitespace::is_trivia).len().max(lead);

    whitespace::push_trivia(out, &code[..lead], start);
    if lead < body_end {
        out.at(start).push_rel(Token::LabelTrailing, lead..body_end);
    }
    whitespace::push_trivia(out, &code[body_end..], start + body_end);
}
