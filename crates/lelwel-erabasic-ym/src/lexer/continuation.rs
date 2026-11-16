//! Line continuation: physical lines between a line consisting solely of `{`
//! and a line consisting solely of `}` form one logical line.
//!
//! Emuera implements this in `EraStreamReader.ReadEnabledLine` by joining the
//! inner lines with a space before lexing. Instead of rewriting the source
//! (which would require a source map), the lexer keeps every span in the
//! original source and handles the block in place:
//!
//! - When a `{` line is found at the start of a line, the block is scanned
//!   once to find its closing `}` line ([`LexerExtras::block_end`]).
//! - Line breaks inside the block become [`Token::ContinuationBreak`], and the
//!   `{` / `}` lines become [`Token::ContinuationOpen`] /
//!   [`Token::ContinuationClose`]. All three are skipped by the parser, so it
//!   sees a single line. The line break after the `}` line is an ordinary
//!   [`Token::LineTerminator`].
//! - Everything that scans "to the end of the line" uses
//!   [`logical_line_len`], which extends to the closing line inside a block.
//!   So raw strings, assignment right-hand sides, FORM text, string literals
//!   and comments may span physical lines, as in Emuera. A `;` comment inside
//!   the block therefore swallows every following inner line, just like the
//!   joined line in Emuera.
//!
//! Since Emuera joins with a space and also appends one after the last inner
//! line, a token spanning lines (e.g. [`Token::RawString`]) keeps the inner
//! line breaks and the one before the `}` line. Its value is obtained by
//! replacing each `\r\n` / `\n` with a single space.
//!
//! Differences from Emuera:
//!
//! - Emuera does not recognize `{` / `}` lines inside a disabled
//!   `[SKIPSTART]` / `[IF]` region. Whether an `[IF]` is enabled is unknown
//!   here, so blocks are always recognized.
//! - Emuera reports the joined line at the `}` line; spans here point to the
//!   original lines.

use logos::Lexer;

use crate::lexer::error::LexerError;
use crate::lexer::{Token, TokenSink};
use crate::model::diagnostic::Diagnostic;

/// State shared with the logos callbacks.
#[derive(Debug, Default, Clone, Copy)]
pub struct LexerExtras {
    /// Start offset of the closing `}` line while inside a continuation
    /// block, i.e. the end of the current logical line.
    pub block_end: Option<usize>,
}

/// Length of the rest of the current logical line, excluding the final line
/// terminator.
///
/// Outside a continuation block this is the rest of the physical line. Inside
/// one, it extends up to the closing `}` line and includes the line break
/// right before it.
pub(crate) fn logical_line_len(lex: &Lexer<'_, Token>) -> usize {
    let pos = lex.span().end;
    match lex.extras.block_end {
        Some(end) if pos <= end => end - pos,
        _ => physical_line_len(lex.remainder()),
    }
}

/// Whether the lexer is at the end of the logical line, i.e.
/// `logical_line_len(lex) == 0`, in constant time.
///
/// Called for every character of FORM text, so it must not scan the rest of
/// the line.
pub(crate) fn is_at_logical_line_end(lex: &Lexer<'_, Token>) -> bool {
    match lex.extras.block_end {
        Some(end) if lex.span().end <= end => lex.span().end == end,
        _ => {
            let rest = lex.remainder();
            rest.is_empty() || rest.starts_with(['\r', '\n'])
        }
    }
}

/// Token for a line break lexed by the main lexer at `span_end`.
pub fn line_break_token(lex: &Lexer<'_, Token>, span_end: usize) -> Token {
    match lex.extras.block_end {
        Some(end) if span_end <= end => Token::ContinuationBreak,
        _ => Token::LineTerminator,
    }
}

/// Handles the start of a physical line outside a continuation block.
///
/// Opens a block on a `{` line and reports a stray `}`. Consumed text is
/// pushed to `out`; the rest of the line is left to the main lexer.
pub fn line_start(
    lex: &mut Lexer<'_, Token>,
    out: &mut TokenSink,
    diags: &mut Vec<Diagnostic<()>>,
) {
    let pos = lex.span().end;
    let rest = lex.remainder();
    // Emuera skips whitespace with `LexicalAnalyzer.SkipWhiteSpace` here.
    // This runs on every line, so the line end is only searched for when
    // the line actually starts with `{` / `}`.
    let lead = rest.len()
        - rest
            .trim_start_matches(super::whitespace::is_inline_ws)
            .len();
    let first = rest.as_bytes().get(lead).copied();
    if !matches!(first, Some(b'{' | b'}')) {
        return;
    }
    let line = &rest[..physical_line_len(rest)];

    match first {
        Some(b'}') => {
            let at = pos + lead;
            diags.push(LexerError::UnexpectedContinuationEnd.into_diagnostic(at..at + 1));
            push_trivia(out, &line[..lead], pos);
            out.push(Token::Error, at..at + 1);
            lex.bump(lead + 1);
        }
        Some(b'{') => {
            let at = pos + lead;
            let Some(block_end) = scan_block(lex.source(), pos + line.len(), diags) else {
                // fall back to an ordinary line so the rest of the file stays intact
                diags.push(LexerError::NotCloseLineContinuation.into_diagnostic(at..at + 1));
                push_trivia(out, &line[..lead], pos);
                out.push(Token::Error, at..at + 1);
                lex.bump(lead + 1);
                return;
            };
            // `line.Trim() != "{"` in Emuera; still treated as an opening line
            push_trivia(out, &line[..lead], pos);
            out.push(Token::ContinuationOpen, at..at + 1);
            push_extra(
                out,
                &line[lead + 1..],
                at + 1,
                LexerError::CharacterAfterContinuation,
                diags,
            );
            lex.bump(line.len());
            lex.extras.block_end = Some(block_end);
        }
        _ => {}
    }
}

/// Handles the start of a physical line inside a continuation block.
///
/// On the closing line, consumes it and leaves the block. On a nested `{`
/// line (already reported by [`scan_block`]), pushes it as an error token.
pub(crate) fn inner_line_start(lex: &mut Lexer<'_, Token>, out: &mut TokenSink) {
    let pos = lex.span().end;
    let rest = lex.remainder();
    let is_close = lex.extras.block_end == Some(pos);
    // only `{` / `}` lines need the line end; see `line_start`
    let first = rest
        .trim_start_matches(is_inline_white_space)
        .as_bytes()
        .first()
        .copied();
    if !is_close && first != Some(b'{') {
        return;
    }
    let line = &rest[..physical_line_len(rest)];
    let body = line.trim_start();
    let lead = line.len() - body.len();

    if is_close {
        push_trivia(out, &line[..lead], pos);
        out.push(Token::ContinuationClose, pos + lead..pos + lead + 1);
        // trailing characters were reported by `scan_block`
        let mut ignored = vec![];
        push_extra(
            out,
            &line[lead + 1..],
            pos + lead + 1,
            LexerError::CharacterAfterContinuationEnd,
            &mut ignored,
        );
        lex.bump(line.len());
        lex.extras.block_end = None;
    } else if body == "{" {
        push_trivia(out, &line[..lead], pos);
        out.push(Token::Error, pos + lead..pos + line.len());
        lex.bump(line.len());
    }
}

/// Finds the closing `}` line of a block whose inner lines start after the
/// line ending at `open_line_end`, and returns the start offset of that line.
///
/// Reports malformed closing lines and nested `{` lines, mirroring the checks
/// in Emuera's `ReadEnabledLine`. Returns `None` if the block is never closed.
fn scan_block(
    source: &str,
    open_line_end: usize,
    diags: &mut Vec<Diagnostic<()>>,
) -> Option<usize> {
    let mut start = open_line_end + source[open_line_end..].find('\n')? + 1;
    loop {
        let rest = &source[start..];
        let line = &rest[..physical_line_len(rest)];
        // Emuera uses `TrimStart` / `TrimEnd`, which accept any white space
        let body = line.trim_start();
        let at = start + (line.len() - body.len());
        if let Some(after) = body.strip_prefix('}') {
            if !after.trim_end().is_empty() {
                let mut ignored = TokenSink::default();
                push_extra(
                    &mut ignored,
                    after,
                    at + 1,
                    LexerError::CharacterAfterContinuationEnd,
                    diags,
                );
            }
            return Some(start);
        }
        // only `TrimStart`: `"{ "` is joined as an ordinary line in Emuera
        if body == "{" {
            diags.push(LexerError::UnexpectedContinuation.into_diagnostic(at..at + 1));
        }
        start += rest.find('\n')? + 1;
    }
}

/// Pushes `text` (starting at `start`) as an error token surrounded by
/// whitespace, reporting `err` if it contains anything but whitespace.
fn push_extra(
    out: &mut TokenSink,
    text: &str,
    start: usize,
    err: LexerError,
    diags: &mut Vec<Diagnostic<()>>,
) {
    let body = text.trim_start();
    let lead = text.len() - body.len();
    let body = body.trim_end();
    let body_start = start + lead;
    let body_end = body_start + body.len();

    push_trivia(out, &text[..lead], start);
    if !body.is_empty() {
        diags.push(err.into_diagnostic(body_start..body_end));
        out.push(Token::Error, body_start..body_end);
    }
    push_trivia(out, &text[lead + body.len()..], body_end);
}

/// Pushes whitespace and line breaks in `text` (starting at `start`) as
/// [`Token::Whitespace`] and [`Token::ContinuationBreak`] tokens.
///
/// `text` must only contain whitespace; line breaks can only appear inside
/// a continuation block.
pub(crate) fn push_trivia(out: &mut TokenSink, text: &str, start: usize) {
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

/// Length of the leading whitespace and line breaks of `text`.
pub fn trivia_len(text: &str) -> usize {
    text.len() - text.trim_start_matches(is_trivia).len()
}

/// Whitespace or a line break inside a logical line.
pub fn is_trivia(c: char) -> bool {
    super::whitespace::is_inline_ws(c) || matches!(c, '\r' | '\n')
}

/// Length of the separator right after a command (a single whitespace
/// character, or a line break inside a continuation block).
pub fn separator_len(text: &str) -> usize {
    match text.chars().next() {
        Some(c) if super::whitespace::is_inline_ws(c) => c.len_utf8(),
        Some('\n') => 1,
        Some('\r') if text[1..].starts_with('\n') => 2,
        _ => 0,
    }
}

/// White space other than line breaks (what `str::trim_start` trims within a
/// line).
fn is_inline_white_space(c: char) -> bool {
    c.is_whitespace() && !matches!(c, '\r' | '\n')
}

fn physical_line_len(rest: &str) -> usize {
    rest.find(['\r', '\n']).unwrap_or(rest.len())
}
