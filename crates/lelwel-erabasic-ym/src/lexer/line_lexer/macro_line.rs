use crate::lexer::{Token, TokenSink};

fn is_inline_ws(c: char) -> bool {
    // Excludes full-width space (U+3000)
    matches!(c, ' ' | '\t' | '\x0C' | '\u{00A0}')
}

pub fn push_label_tail(out: &mut TokenSink, code: &str, start: usize) {
    let trimmed = code.trim_start_matches(is_inline_ws);
    let lead = code.len() - trimmed.len();
    let body = trimmed.trim_end_matches(is_inline_ws);

    let body_start = start + lead;
    let body_end = body_start + body.len();
    let end = start + code.len();

    if lead > 0 {
        out.push(Token::Whitespace, start..body_start);
    }
    if !body.is_empty() {
        out.push(Token::LabelTrailing, body_start..body_end);
    }
    if body_end < end {
        out.push(Token::Whitespace, body_end..end);
    }
}
