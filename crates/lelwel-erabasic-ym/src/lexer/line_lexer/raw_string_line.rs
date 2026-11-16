use crate::lexer::continuation;
use crate::lexer::{Token, TokenSink};

/// Tokenizes the tail of a raw-string command line.
///
/// Everything after the command up to the end of the logical line is raw text
/// and is not tokenized further. Only a *single* leading inline whitespace
/// character is split off as the separator (`Token::Whitespace`); any further
/// whitespace is part of the string and stays in `Token::RawString`. Inside a
/// line continuation block, a line break may also be the separator
/// (`Token::ContinuationBreak`), and the raw text may span physical lines.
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
///   the end of the logical line (see `continuation::logical_line_len`).
/// * `start` - Absolute byte offset of `line` within the source.
pub fn push_raw_string_tail(out: &mut TokenSink, line: &str, start: usize) {
    let ws_len = continuation::separator_len(line);
    let body_start = start + ws_len;

    continuation::push_trivia(out, &line[..ws_len], start);
    if ws_len < line.len() {
        out.push(Token::RawString, body_start..start + line.len());
    }
}
