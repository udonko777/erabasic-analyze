//! Whitespace and line breaks within a logical line.

use crate::lexer::{Token, TokenSink};

/// Inline whitespace that may appear within a line (excludes line terminators).
pub(super) fn is_inline_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\x0C' | '\u{00A0}' | '\u{3000}')
}

/// Whitespace or a line break inside a logical line.
pub(super) fn is_trivia(c: char) -> bool {
    is_inline_ws(c) || matches!(c, '\r' | '\n')
}

/// Length of the leading whitespace and line breaks of `text`.
pub(super) fn trivia_len(text: &str) -> usize {
    text.len() - text.trim_start_matches(is_trivia).len()
}

/// Length of the separator right after a command (a single whitespace
/// character, or a line break inside a continuation block).
pub(super) fn separator_len(text: &str) -> usize {
    match text.chars().next() {
        Some(c) if is_inline_ws(c) => c.len_utf8(),
        Some('\n') => 1,
        Some('\r') if text[1..].starts_with('\n') => 2,
        _ => 0,
    }
}

/// Pushes whitespace and line breaks in `text` (starting at `start`) as
/// [`Token::Whitespace`] and [`Token::ContinuationBreak`] tokens.
///
/// `text` must only contain whitespace; line breaks can only appear inside
/// a continuation block.
pub(super) fn push_trivia(out: &mut TokenSink, text: &str, start: usize) {
    let mut run_start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let len = match c {
            '\n' => 1,
            '\r' if chars.peek().is_some_and(|&(_, c)| c == '\n') => {
                chars.next();
                2
            }
            _ => continue,
        };
        if i > run_start {
            out.push(Token::Whitespace, start + run_start..start + i);
        }
        out.push(Token::ContinuationBreak, start + i..start + i + len);
        run_start = i + len;
    }
    if text.len() > run_start {
        out.push(Token::Whitespace, start + run_start..start + text.len());
    }
}
