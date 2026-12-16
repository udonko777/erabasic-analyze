//! `[IF name]` / `[IF_DEBUG]` / `[IF_NDEBUG]` / `[ELSEIF name]` / `[ELSE]` /
//! `[ENDIF]` lines.
//!
//! Emuera handles these in `ErbLoader.loadErb` / `PPState`, before parsing,
//! one physical line at a time: lines in a disabled branch are dropped. So a
//! branch need not contain whole statements; it may cut across a block, e.g.
//! wrap a single `CASE` of a `SELECTCASE`.
//!
//! Which branch is enabled depends on the debug mode and on the `#DEFINE`
//! macros of the ERH files, neither of which is known here. For now, every
//! directive line becomes a single [`Token::ConditionalDirective`] that the
//! parser skips, so the lines of all branches are parsed as if there were no
//! directives. Like a `[SKIPSTART]` region, the directive leaves an empty line
//! behind.
//!
//! A directive is recognized only at the start of a line, after whitespace
//! and `;!;` / `;#;` markers (see `skip`).
//!
//! Differences from Emuera:
//!
//! - Every branch is parsed, so alternative branches that open different
//!   blocks (e.g. an `IF` in both) do not parse correctly.
//! - Nesting and pairing of the directives are not checked.
//! - The argument is not checked: Emuera warns about a missing argument of
//!   `[IF]` / `[ELSEIF]` and an extra one of the others.
//! - Emuera treats any line starting with `[` (but not `[[`) as a directive
//!   and warns about unknown ones. Only the directives above are recognized
//!   here; anything else is lexed as usual.

use crate::lexer::Token;
use crate::lexer::error::ErrorSink;
use crate::lexer::error::LexerError;
use crate::lexer::logical_line::{LineKind, LogicalLine, PhysicalLine, line_head, report_junk};
use crate::lexer::whitespace::is_inline_ws;

const NAMES: [&str; 6] = ["IF", "IF_DEBUG", "IF_NDEBUG", "ELSEIF", "ELSE", "ENDIF"];

/// The logical line of the conditional directive on `line`, or `None` if
/// `line` is not a directive line.
pub(super) fn directive(
    source: &str,
    line: &PhysicalLine,
    diags: &mut ErrorSink,
) -> Option<LogicalLine> {
    let at = line_head(source, line);
    let rest = &source[at..line.text.end];
    let after_bracket = rest.strip_prefix('[')?;
    let name_len = after_bracket
        .find(|c: char| c == ']' || is_inline_ws(c))
        .unwrap_or(after_bracket.len());
    if !NAMES.contains(&&after_bracket[..name_len]) {
        return None;
    }

    match rest.find(']') {
        Some(close) => report_junk(
            source,
            at + close + 1..line.text.end,
            LexerError::CharacterAfterConditionalDirective,
            diags,
        ),
        None => diags.push(
            LexerError::UnterminatedConditionalDirective,
            at..line.text.end,
        ),
    }

    Some(LogicalLine {
        kind: LineKind::Directive {
            head: line.text.start..at,
            token: Token::ConditionalDirective,
        },
        body: at..line.text.end,
        terminator: line.terminator.clone(),
    })
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::*;

    fn body(source: &str) -> Option<Range<usize>> {
        let line = PhysicalLine::at(source, 0);
        directive(source, &line, &mut ErrorSink::default()).map(|l| l.body)
    }

    #[test]
    fn recognizes_directives() {
        assert_eq!(body("[IF_DEBUG]\n"), Some(0..10));
        assert_eq!(body("  [IF HOGE]"), Some(2..11));
        assert_eq!(body(";#;[ENDIF]"), Some(3..10));
        assert_eq!(body("[ELSE]"), Some(0..6));
    }

    #[test]
    fn ignores_other_lines() {
        assert_eq!(body("[[A]] = 1"), None);
        assert_eq!(body("[IFX]"), None);
        assert_eq!(body("[SKIPSTART]"), None);
        assert_eq!(body("PRINTL [IF_DEBUG]"), None);
    }
}
