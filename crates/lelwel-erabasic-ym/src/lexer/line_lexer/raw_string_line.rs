use crate::lexer::{Token, TokenSink};

fn is_inline_ws(c: char) -> bool {
    // Excludes full-width space (U+3000)
    matches!(c, ' ' | '\t' | '\x0C' | '\u{00A0}')
}

/// Tokenizes the tail of a raw-string command line.
///
/// Everything after the command up to the end of the line is raw text and is
/// not tokenized further. Only a *single* leading inline whitespace character
/// is split off as the separator (`Token::Whitespace`); any further whitespace
/// is part of the string and stays in `Token::RawString`.
///
/// ```text
/// PRINT␣␣foo   →  RawStringCommand, Whitespace("␣"), RawString("␣foo")
/// PRINT␣foo   →  RawStringCommand, Whitespace("␣"), RawString("foo")
/// PRINT      →  RawStringCommand
/// ```
///
/// # Arguments
///
/// * `out` - Sink that receives the produced tokens and their spans.
/// * `line` - Text from immediately after the `RawStringCommand` token up to
///   (but not including) the line terminator.
/// * `start` - Absolute byte offset of `line` within the source.
pub fn push_raw_string_tail(out: &mut TokenSink, line: &str, start: usize) {
    let ws_len = line
        .chars()
        .next()
        .filter(|&c| is_inline_ws(c))
        .map_or(0, char::len_utf8);
    let body_start = start + ws_len;

    if ws_len > 0 {
        out.push(Token::Whitespace, start..body_start);
    }
    if ws_len < line.len() {
        out.push(Token::RawString, body_start..start + line.len());
    }
}
