//! Whitespace and line breaks within a logical line.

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
