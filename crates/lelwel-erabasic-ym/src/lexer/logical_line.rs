//! Splitting the source into logical lines, the unit the lexer works on.
//!
//! A logical line is usually one physical line. Line continuation joins the
//! physical lines between a line consisting solely of `{` and a line
//! consisting solely of `}` into one logical line. Emuera implements this in
//! `EraStreamReader.ReadEnabledLine` by joining the inner lines with a space
//! before lexing. Instead of rewriting the source (which would require a
//! source map), the inner lines are kept as they are: the body of a block is
//! a contiguous slice of the source, so it is lexed like any other line, and
//! every span still points into the original source.
//!
//! raw strings, assignment right-hand sides, FORM text, string literals and
//! comments may span the physical lines of a block, as in Emuera. A `;`
//! comment inside a block therefore swallows every following inner line,
//! just like the joined line in Emuera.
//!
//! Tokens:
//!
//! - The `{` / `}` lines become [`Token::ContinuationOpen`] /
//!   [`Token::ContinuationClose`], and line breaks inside the body
//!   [`Token::ContinuationBreak`]. All three are skipped by the parser, so it
//!   sees a single line.
//! - The line break ending a logical line is a [`Token::LineTerminator`].
//!
//! Since Emuera joins with a space and also appends one after the last inner
//! line, the body includes the line break right after the `{` line and the
//! one right before the `}` line. A token spanning lines (e.g.
//! [`Token::RawString`]) keeps these line breaks; its value is obtained by
//! replacing each `\r\n` / `\n` with a single space.
//!
//! Differences from Emuera:
//!
//! - Emuera does not recognize `{` / `}` lines inside a disabled
//!   `[SKIPSTART]` / `[IF]` region. Whether an `[IF]` is enabled is unknown
//!   here, so blocks are always recognized.
//! - Emuera reports the joined line at the `}` line; spans here point to the
//!   original lines.
//! - A nested `{` line is an error in Emuera. It is reported here too, but
//!   then lexed as an ordinary `{` inside the body.

use std::ops::Range;

use crate::lexer::error::LexerError;
use crate::lexer::whitespace::{is_inline_ws, push_trivia};
use crate::lexer::{Token, TokenSink};
use crate::model::diagnostic::Diagnostic;

/// One logical line of the source. All ranges are byte offsets into the
/// source.
#[derive(Debug, Clone)]
pub(crate) struct LogicalLine {
    /// Text before the body: the `{` line of a block, or a stray `{` / `}`.
    pub open: Option<BraceLine>,
    /// The text to lex. Inside a block, it spans from the end of the `{`
    /// line to the start of the `}` line, including both line breaks.
    pub body: Range<usize>,
    /// The `}` line of a block.
    pub close: Option<BraceLine>,
    /// The line break ending this line, absent at the end of input.
    pub terminator: Option<Range<usize>>,
}

impl LogicalLine {
    /// A logical line that is just one physical line.
    fn plain(line: &PhysicalLine) -> Self {
        Self {
            open: None,
            body: line.text.clone(),
            close: None,
            terminator: line.terminator.clone(),
        }
    }
}

/// A `{` / `}` at the start of a physical line, which the lexer does not see.
#[derive(Debug, Clone)]
pub(crate) struct BraceLine {
    /// Token for the brace: a continuation token, or [`Token::Error`] if
    /// the brace does not open or close a block.
    pub token: Token,
    /// Whitespace before the brace.
    pub lead: Range<usize>,
    /// The brace itself.
    pub brace: Range<usize>,
    /// Rest of the physical line after the brace, excluding the line break.
    /// Only whitespace is allowed here; anything else was already reported.
    pub trailing: Range<usize>,
}

impl BraceLine {
    /// Pushes the tokens of this line: whitespace, the brace, and any
    /// characters after it as [`Token::Error`].
    pub fn push_to(&self, out: &mut TokenSink, source: &str) {
        push_trivia(out, &source[self.lead.clone()], self.lead.start);
        out.push(self.token, self.brace.clone());

        let junk = trim(source, self.trailing.clone());
        push_trivia(
            out,
            &source[self.trailing.start..junk.start],
            self.trailing.start,
        );
        if !junk.is_empty() {
            out.push(Token::Error, junk.clone());
        }
        push_trivia(out, &source[junk.end..self.trailing.end], junk.end);
    }
}

/// Splits `source` into logical lines, reporting malformed `{` / `}` lines.
pub(crate) fn split(source: &str, diags: &mut Vec<Diagnostic<()>>) -> Vec<LogicalLine> {
    let mut lines = vec![];
    let mut pos = 0;
    while pos < source.len() {
        let logical = logical_line(source, PhysicalLine::at(source, pos), diags);
        pos = logical
            .terminator
            .as_ref()
            .map_or(source.len(), |terminator| terminator.end);
        lines.push(logical);
    }
    lines
}

/// The logical line starting at the `line`.
fn logical_line(source: &str, line: PhysicalLine, diags: &mut Vec<Diagnostic<()>>) -> LogicalLine {
    let Some(brace) = line.leading_brace(source, is_inline_ws) else {
        return LogicalLine::plain(&line);
    };
    let (lead, brace_at) = line.brace_spans(source, is_inline_ws);
    let err = match brace {
        Brace::Open => match find_close(source, &line, diags) {
            Some(close) => return block(source, &line, lead, brace_at, &close, diags),
            None => LexerError::NotCloseLineContinuation,
        },
        Brace::Close => LexerError::UnexpectedContinuationEnd,
    };
    diags.push(err.into_diagnostic(brace_at.clone()));
    stray_brace(&line, lead, brace_at)
}

/// A `{` / `}` that does not open or close a block. It becomes an error
/// token and the rest of the line is lexed as usual.
fn stray_brace(line: &PhysicalLine, lead: Range<usize>, brace: Range<usize>) -> LogicalLine {
    LogicalLine {
        open: Some(BraceLine {
            token: Token::Error,
            lead,
            trailing: brace.end..brace.end,
            brace: brace.clone(),
        }),
        body: brace.end..line.text.end,
        close: None,
        terminator: line.terminator.clone(),
    }
}

/// A block from the `{` line `open` to the `}` line `close`.
fn block(
    source: &str,
    open: &PhysicalLine,
    lead: Range<usize>,
    brace: Range<usize>,
    close: &PhysicalLine,
    diags: &mut Vec<Diagnostic<()>>,
) -> LogicalLine {
    // `line.Trim() != "{"` in Emuera; still treated as an opening line
    let trailing = brace.end..open.text.end;
    report_junk(
        source,
        trailing.clone(),
        LexerError::CharacterAfterContinuation,
        diags,
    );

    // Emuera uses `TrimStart` here, which accepts any white space
    let (close_lead, close_brace) = close.brace_spans(source, char::is_whitespace);
    LogicalLine {
        open: Some(BraceLine {
            token: Token::ContinuationOpen,
            lead,
            brace,
            trailing,
        }),
        body: open.text.end..close.text.start,
        close: Some(BraceLine {
            token: Token::ContinuationClose,
            lead: close_lead,
            trailing: close_brace.end..close.text.end,
            brace: close_brace,
        }),
        terminator: close.terminator.clone(),
    }
}

/// Finds the closing `}` line of the block opened by the `{` line `open`.
///
/// Reports malformed closing lines and nested `{` lines, mirroring the checks
/// in Emuera's `ReadEnabledLine`. Returns `None` without reporting anything
/// if the block is never closed.
fn find_close(
    source: &str,
    open: &PhysicalLine,
    diags: &mut Vec<Diagnostic<()>>,
) -> Option<PhysicalLine> {
    let mut found = vec![];
    let mut line = open.next(source)?;
    loop {
        // Emuera uses `TrimStart` / `TrimEnd`, which accept any white space
        let text = &source[line.text.clone()];
        let (_, brace_at) = line.brace_spans(source, char::is_whitespace);
        match line.leading_brace(source, char::is_whitespace) {
            Some(Brace::Close) => {
                let trailing = brace_at.end..line.text.end;
                report_junk(
                    source,
                    trailing,
                    LexerError::CharacterAfterContinuationEnd,
                    &mut found,
                );
                diags.append(&mut found);
                return Some(line);
            }
            // only `TrimStart`: `"{ "` is joined as an ordinary line in Emuera
            Some(Brace::Open) if text.trim_start() == "{" => {
                let err = LexerError::UnexpectedContinuation;
                found.push(err.into_diagnostic(brace_at));
            }
            _ => {}
        }
        line = line.next(source)?;
    }
}

/// Reports `err` if `range` contains anything but whitespace.
fn report_junk(
    source: &str,
    range: Range<usize>,
    err: LexerError,
    diags: &mut Vec<Diagnostic<()>>,
) {
    let junk = trim(source, range);
    if !junk.is_empty() {
        diags.push(err.into_diagnostic(junk));
    }
}

/// `range` with leading and trailing white space removed.
fn trim(source: &str, range: Range<usize>) -> Range<usize> {
    let text = &source[range.clone()];
    let start = range.start + (text.len() - text.trim_start().len());
    let end = range.start + text.trim_end().len();
    start..end.max(start)
}

/// A brace at the start of a physical line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Brace {
    /// `{`, opening a block.
    Open,
    /// `}`, closing a block.
    Close,
}

/// A physical line, split into its text and line break.
#[derive(Debug, Clone)]
struct PhysicalLine {
    /// The line without its line break.
    text: Range<usize>,
    /// `\n` or `\r\n`, absent on the last line.
    terminator: Option<Range<usize>>,
}

impl PhysicalLine {
    /// The physical line starting at `start`.
    fn at(source: &str, start: usize) -> Self {
        let rest = &source[start..];
        let Some(len) = rest.find('\n') else {
            return Self {
                text: start..source.len(),
                terminator: None,
            };
        };
        let line = &rest[..len];
        let text_end = start + line.strip_suffix('\r').unwrap_or(line).len();
        let newline = start + len;
        Self {
            text: start..text_end,
            terminator: Some(text_end..newline + 1),
        }
    }

    /// The following physical line, if this one has a line break.
    fn next(&self, source: &str) -> Option<Self> {
        let end = self.terminator.as_ref()?.end;
        Some(Self::at(source, end))
    }

    /// Length of the leading white space, as defined by `is_ws`.
    fn lead_len(&self, source: &str, is_ws: fn(char) -> bool) -> usize {
        let text = &source[self.text.clone()];
        text.len() - text.trim_start_matches(is_ws).len()
    }

    /// Ranges of the leading white space and the byte right after it, where a
    /// brace would be.
    fn brace_spans(&self, source: &str, is_ws: fn(char) -> bool) -> (Range<usize>, Range<usize>) {
        let lead = self.text.start..self.text.start + self.lead_len(source, is_ws);
        let brace = lead.end..lead.end + 1;
        (lead, brace)
    }

    /// The `{` or `}` after the leading white space, if any.
    fn leading_brace(&self, source: &str, is_ws: fn(char) -> bool) -> Option<Brace> {
        let at = self.text.start + self.lead_len(source, is_ws);
        match source[at..self.text.end].bytes().next()? {
            b'{' => Some(Brace::Open),
            b'}' => Some(Brace::Close),
            _ => None,
        }
    }
}
