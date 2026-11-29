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
//!   `[SKIPSTART]` / `[IF]` region. A `[SKIPSTART]` region is a single
//!   token (see [`skip`]), but whether an `[IF]` is enabled is unknown here
//!   (see [`conditional`]), so blocks are always recognized inside one.
//! - Emuera reports the joined line at the `}` line; spans here point to the
//!   original lines.
//! - A nested `{` line is an error in Emuera. It is reported here too, but
//!   then lexed as an ordinary `{` inside the body.

mod conditional;
mod skip;

use std::iter;
use std::ops::Range;

use crate::lexer::Token;
use crate::lexer::error::LexerError;
use crate::lexer::whitespace::is_inline_ws;
use crate::model::diagnostic::Diagnostic;

/// One logical line of the source. All ranges are byte offsets into the
/// source.
#[derive(Debug, Clone)]
pub(super) struct LogicalLine {
    /// What surrounds the body.
    pub(super) kind: LineKind,
    /// The text to lex. Inside a block, it spans from the end of the `{`
    /// line to the start of the `}` line, including both line breaks.
    pub(super) body: Range<usize>,
    /// The line break ending this line, absent at the end of input.
    pub(super) terminator: Option<Range<usize>>,
}

/// The kind of a logical line, by the `{` / `}` lines around its body.
#[derive(Debug, Clone)]
pub(super) enum LineKind {
    /// Just one physical line.
    Plain,
    /// A `{` / `}` that does not open or close a block, followed by the
    /// body on the same physical line. The brace becomes a
    /// [`Token::Error`]; its `trailing` is always empty.
    Stray(BraceLine),
    /// A block from the `{` line to the `}` line. The braces become
    /// [`Token::ContinuationOpen`] / [`Token::ContinuationClose`].
    Block { open: BraceLine, close: BraceLine },
    /// A `[SKIPSTART]` / `[SKIPEND]` region ([`Token::SkipRegion`]) or a
    /// conditional directive line ([`Token::ConditionalDirective`]). The body
    /// becomes a single `token` without being lexed; `head` (whitespace and
    /// `;!;` / `;#;` markers before the directive) is lexed as usual.
    Directive { head: Range<usize>, token: Token },
}

impl LogicalLine {
    /// A logical line that is just one physical line.
    fn plain(line: &PhysicalLine) -> Self {
        Self {
            kind: LineKind::Plain,
            body: line.text.clone(),
            terminator: line.terminator.clone(),
        }
    }
}

/// A `{` / `}` at the start of a physical line, which the lexer does not see.
#[derive(Debug, Clone)]
pub(super) struct BraceLine {
    /// Whitespace before the brace.
    pub(super) lead: Range<usize>,
    /// The brace itself.
    pub(super) brace: Range<usize>,
    /// Rest of the physical line after the brace, excluding the line break.
    /// Only whitespace is allowed here; anything else was already reported.
    pub(super) trailing: Range<usize>,
}

impl BraceLine {
    fn new(brace: LeadingBrace, trailing: Range<usize>) -> Self {
        Self {
            lead: brace.lead,
            brace: brace.span,
            trailing,
        }
    }
}

/// Splits `source` into logical lines, reporting malformed `{` / `}` lines
/// and SKIP regions.
pub(super) fn split(source: &str, diags: &mut Vec<Diagnostic<()>>) -> Vec<LogicalLine> {
    let mut lines = vec![];
    let mut pos = 0;
    while pos < source.len() {
        let line = PhysicalLine::at(source, pos);
        let logical = skip::region(source, &line, diags)
            .or_else(|| conditional::directive(source, &line, diags))
            .unwrap_or_else(|| logical_line(source, line, diags));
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

    #[expect(clippy::collapsible_if)]
    if brace.kind == Brace::Open {
        if let Some(end) = find_close(source, &line) {
            return block(source, &line, brace, end, diags);
        }
    }

    let err = match brace.kind {
        Brace::Open => LexerError::NotCloseLineContinuation,
        Brace::Close => LexerError::UnexpectedContinuationEnd,
    };
    diags.push(err.into_diagnostic(brace.span.clone()));
    stray_brace(&line, brace)
}

/// A `{` / `}` that does not open or close a block. It becomes an error
/// token and the rest of the line is lexed as usual.
fn stray_brace(line: &PhysicalLine, brace: LeadingBrace) -> LogicalLine {
    let body = line.after(&brace);
    LogicalLine {
        kind: LineKind::Stray(BraceLine::new(brace, body.start..body.start)),
        body,
        terminator: line.terminator.clone(),
    }
}

/// A block from the `{` line `open` to the `}` line `end`.
fn block(
    source: &str,
    open: &PhysicalLine,
    open_brace: LeadingBrace,
    end: BlockEnd,
    diags: &mut Vec<Diagnostic<()>>,
) -> LogicalLine {
    let BlockEnd {
        nested,
        close,
        close_brace,
    } = end;

    // `line.Trim() != "{"` in Emuera; still treated as an opening line
    let open_trailing = open.after(&open_brace);
    report_junk(
        source,
        open_trailing.clone(),
        LexerError::CharacterAfterContinuation,
        diags,
    );
    diags.extend(
        nested
            .into_iter()
            .map(|at| LexerError::UnexpectedContinuation.into_diagnostic(at)),
    );
    let close_trailing = close.after(&close_brace);
    report_junk(
        source,
        close_trailing.clone(),
        LexerError::CharacterAfterContinuationEnd,
        diags,
    );

    LogicalLine {
        kind: LineKind::Block {
            open: BraceLine::new(open_brace, open_trailing),
            close: BraceLine::new(close_brace, close_trailing),
        },
        body: open.text.end..close.text.start,
        terminator: close.terminator,
    }
}

struct BlockEnd {
    /// Nested `{` lines, which Emuera rejects.
    nested: Vec<Range<usize>>,
    close: PhysicalLine,
    close_brace: LeadingBrace,
}

/// Finds the `}` line closing the block opened by `open`.
///
/// Returns `None` if the block is never closed. Nested `{` lines found on the
/// way are then dropped, so they are not reported in that case.
fn find_close(source: &str, open: &PhysicalLine) -> Option<BlockEnd> {
    let mut nested = vec![];
    let inner = iter::successors(open.next(source), |line| line.next(source));
    for line in inner {
        // Emuera uses `TrimStart`, which accepts any white space
        let Some(brace) = line.leading_brace(source, char::is_whitespace) else {
            continue;
        };
        match brace.kind {
            Brace::Close => {
                return Some(BlockEnd {
                    nested,
                    close: line,
                    close_brace: brace,
                });
            }
            // only `TrimStart`: `"{ "` is joined as an ordinary line in Emuera
            Brace::Open if line.after(&brace).is_empty() => nested.push(brace.span),
            Brace::Open => {}
        }
    }
    None
}

/// The offset after the leading whitespace and `;!;` / `;#;` markers of
/// `line`, where a `[SKIPSTART]` / `[IF]` directive may start.
fn line_head(source: &str, line: &PhysicalLine) -> usize {
    let mut rest = &source[line.text.clone()];
    loop {
        rest = rest.trim_start_matches(is_inline_ws);
        match rest
            .strip_prefix(";!;")
            .or_else(|| rest.strip_prefix(";#;"))
        {
            Some(after) => rest = after,
            None => break,
        }
    }
    line.text.end - rest.len()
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
pub(super) fn trim(source: &str, range: Range<usize>) -> Range<usize> {
    let text = &source[range.clone()];
    let start = range.start + (text.len() - text.trim_start().len());
    start..start + text.trim().len()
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

/// A `{` / `}` found after the leading white space of a physical line.
struct LeadingBrace {
    kind: Brace,
    /// White space before the brace.
    lead: Range<usize>,
    /// The brace itself.
    span: Range<usize>,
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

    /// The `{` or `}` after the leading white space, if any.
    fn leading_brace(&self, source: &str, is_ws: fn(char) -> bool) -> Option<LeadingBrace> {
        let rest = source[self.text.clone()].trim_start_matches(is_ws);
        let kind = match rest.bytes().next()? {
            b'{' => Brace::Open,
            b'}' => Brace::Close,
            _ => return None,
        };
        let at = self.text.end - rest.len();
        Some(LeadingBrace {
            kind,
            lead: self.text.start..at,
            span: at..at + 1,
        })
    }

    /// Rest of the line after `brace`, excluding the line break.
    fn after(&self, brace: &LeadingBrace) -> Range<usize> {
        brace.span.end..self.text.end
    }
}
