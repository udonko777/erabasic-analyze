//! `[SKIPSTART]` / `[SKIPEND]` regions.
//!
//! Emuera handles these in `ErbLoader.loadErb` / `PPState`, before lexing:
//! every line from a `[SKIPSTART]` line to the next `[SKIPEND]` line is
//! dropped without being lexed, and line continuation is not recognized in
//! between. So the region is effectively a block comment, and it becomes a
//! single [`Token::SkipRegion`] here, from the `[` of `[SKIPSTART]` to the end
//! of the `[SKIPEND]` line. The parser skips it, so it sees an empty line.
//!
//! A directive is recognized only at the start of a line, after whitespace
//! and `;!;` / `;#;` markers (Emuera's `LexicalAnalyzer.SkipWhiteSpace`
//! skips `;#;` only in debug mode; like the rest of the lexer, it is always
//! skipped here). The markers are lexed as usual, so the parser sees them.
//!
//! Differences from Emuera:
//!
//! - Inside a region, Emuera still evaluates every line starting with `[` as
//!   a directive: a nested `[SKIPSTART]` is warned about and ignored, and an
//!   `[IF]` / `[ENDIF]` pushes / pops the directive stack, which can keep a
//!   region open past its `[SKIPEND]`. Here the inner lines are never looked
//!   at, so the first `[SKIPEND]` line always closes the region.
//! - Emuera warns about any character after the directive, including
//!   whitespace; only non-whitespace is reported here.
//! - `[SKIPSTART X]` (an argument) is ignored and `[SKIPSTART` (no `]`) is
//!   accepted with a warning by Emuera. Only the exact `[SKIPSTART]` /
//!   `[SKIPEND]` are recognized here; anything else is lexed as usual.

use std::iter;
use std::ops::Range;

#[cfg(doc)]
use crate::lexer::Token;
use crate::lexer::error::LexerError;
use crate::lexer::logical_line::{LineKind, LogicalLine, PhysicalLine, report_junk};
use crate::lexer::whitespace::is_inline_ws;
use crate::model::diagnostic::Diagnostic;

/// The logical line of the SKIP region starting at `line`, or `None` if
/// `line` is not a `[SKIPSTART]` / `[SKIPEND]` line.
///
/// A `[SKIPEND]` without a `[SKIPSTART]` is reported and its line alone becomes
/// the region, since Emuera ignores it. A `[SKIPSTART]` without a `[SKIPEND]`
/// extends to the end of the input.
pub(super) fn region(
    source: &str,
    line: &PhysicalLine,
    diags: &mut Vec<Diagnostic<()>>,
) -> Option<LogicalLine> {
    let start = directive_at(source, line)?;
    report_trailing(source, line, &start, diags);

    let last = match start.directive {
        Directive::SkipEnd => {
            diags.push(LexerError::UnexpectedSkipEnd.into_diagnostic(start.span.clone()));
            line.clone()
        }
        Directive::SkipStart => find_end(source, line, diags).unwrap_or_else(|last| {
            diags.push(LexerError::UnterminatedSkip.into_diagnostic(start.span.clone()));
            last
        }),
    };

    Some(LogicalLine {
        kind: LineKind::Skip {
            head: line.text.start..start.span.start,
        },
        body: start.span.start..last.text.end,
        terminator: last.terminator,
    })
}

/// Finds the `[SKIPEND]` line closing the region opened at `start`.
///
/// Returns the last line of the input as `Err` if there is none.
fn find_end(
    source: &str,
    start: &PhysicalLine,
    diags: &mut Vec<Diagnostic<()>>,
) -> Result<PhysicalLine, PhysicalLine> {
    let mut last = start.clone();
    // the empty "line" after a trailing line break is not a line
    let inner = iter::successors(start.next(source), |line| line.next(source))
        .take_while(|line| line.text.start < source.len());
    for line in inner {
        match directive_at(source, &line) {
            Some(end) if end.directive == Directive::SkipEnd => {
                report_trailing(source, &line, &end, diags);
                return Ok(line);
            }
            _ => last = line,
        }
    }
    Err(last)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Directive {
    SkipStart,
    SkipEnd,
}

impl Directive {
    const ALL: [Self; 2] = [Self::SkipStart, Self::SkipEnd];

    const fn text(self) -> &'static str {
        match self {
            Self::SkipStart => "[SKIPSTART]",
            Self::SkipEnd => "[SKIPEND]",
        }
    }
}

/// A `[SKIPSTART]` / `[SKIPEND]` at the start of a physical line.
struct DirectiveAt {
    directive: Directive,
    /// The directive itself, from `[` to `]`.
    span: Range<usize>,
}

/// The directive after the leading whitespace and `;!;` / `;#;` markers of
/// `line`, if any.
fn directive_at(source: &str, line: &PhysicalLine) -> Option<DirectiveAt> {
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
    let directive = Directive::ALL
        .into_iter()
        .find(|d| rest.starts_with(d.text()))?;
    let at = line.text.end - rest.len();
    Some(DirectiveAt {
        directive,
        span: at..at + directive.text().len(),
    })
}

/// Reports characters after the directive, which Emuera ignores.
fn report_trailing(
    source: &str,
    line: &PhysicalLine,
    directive: &DirectiveAt,
    diags: &mut Vec<Diagnostic<()>>,
) {
    report_junk(
        source,
        directive.span.end..line.text.end,
        LexerError::CharacterAfterSkipDirective,
        diags,
    );
}
