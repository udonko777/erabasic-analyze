//! `textDocument/foldingRange`: functions, indentation and `; region` markers.
//!
//! Once a language server provides folding ranges, VS Code stops computing
//! its own indentation-based ranges for the document. Those, together with
//! the `; region` / `; endregion` markers from `language-configuration.json`
//! that it evaluates along with them, are therefore recomputed here with the
//! same algorithm, so that providing function folds takes nothing away.

use erabasic_analyze::ast::{AstNode, Definition, File};
use tower_lsp_server::ls_types::{FoldingRange, FoldingRangeKind};

use crate::line_index::LineIndex;

/// The tab width used to compare indentation. The request does not carry
/// the editor's setting; it only matters for lines that mix tabs and spaces.
const TAB_SIZE: usize = 4;

/// Parses `text` and returns its folding ranges, sorted by start line.
pub(crate) fn folding_ranges(text: &str) -> Vec<FoldingRange> {
    let index = LineIndex::new(text);
    let lines: Vec<&str> = index.lines().collect();

    // Function ranges come first so that they win over an indentation range
    // starting on the same line (see the dedup below).
    let mut ranges = function_ranges(text, &index);
    ranges.extend(indent_ranges(&lines));
    // Stable: on equal start lines the function range stays in front.
    ranges.sort_by_key(|r| r.start_line);
    // A client can show only one fold per start line.
    ranges.dedup_by_key(|r| r.start_line);
    ranges
}

/// One range per function, from its `@` line to its last line of code.
fn function_ranges(text: &str, index: &LineIndex<'_>) -> Vec<FoldingRange> {
    let mut diags = Vec::new();
    let cst = erabasic_analyze::parse_text(text, &mut diags);
    File::root(&cst)
        .definitions()
        .filter_map(|def| match def {
            Definition::Function(f) => {
                let start = index.position(f.span().start).line;
                let content = f.body()?.content_span()?;
                // The span ends after the line terminator of the last line;
                // its last byte is still on that line.
                let end = index.position(content.end.saturating_sub(1)).line;
                (end > start).then(|| FoldingRange {
                    start_line: start,
                    end_line: end,
                    ..FoldingRange::default()
                })
            }
            Definition::Inner(_) => None,
        })
        .collect()
}

/// VS Code's indentation-based folding (`IndentRangeProvider`, not
/// off-side), including its folding markers.
///
/// Walks the lines bottom-up. A line starts a range when the next non-blank
/// line below it is indented deeper; the range runs up to the line before the
/// next line indented no deeper than itself.
fn indent_ranges(lines: &[&str]) -> Vec<FoldingRange> {
    struct Open {
        /// Indentation of the line, or `None` for an `; endregion` marker.
        indent: Option<usize>,
        /// The topmost line seen so far at this indentation.
        end_above: usize,
        /// The line it was opened at (for a marker, the marker's own line).
        line: usize,
    }

    let mut ranges = Vec::new();
    // A sentinel below the last line, shallower than any real indentation.
    let mut open = vec![Open {
        indent: None,
        end_above: lines.len(),
        line: lines.len(),
    }];
    for (line, &content) in lines.iter().enumerate().rev() {
        let Some(indent) = indent_level(content) else {
            continue; // blank
        };
        match marker(content) {
            Some(Marker::Start) => {
                // Close the innermost `; endregion` below, discarding any
                // indentation range opened in between.
                if let Some(i) = open.iter().skip(1).rposition(|o| o.indent.is_none()) {
                    let i = i + 1;
                    open.truncate(i + 1);
                    let end = &mut open[i];
                    ranges.push(FoldingRange {
                        start_line: to_u32(line),
                        end_line: to_u32(end.line),
                        kind: Some(FoldingRangeKind::Region),
                        ..FoldingRange::default()
                    });
                    *end = Open {
                        indent: Some(indent),
                        end_above: line,
                        line,
                    };
                    continue;
                }
                // Unmatched: treat it as an ordinary line.
            }
            Some(Marker::End) => {
                open.push(Open {
                    indent: None,
                    end_above: line,
                    line,
                });
                continue;
            }
            None => {}
        }

        // `None` (sentinel or marker) compares as shallower than any indent.
        let deeper = |o: &Open| o.indent.is_some_and(|i| i > indent);
        if open.last().is_some_and(deeper) {
            while open.last().is_some_and(deeper) {
                open.pop();
            }
            let end = open.last().map_or(lines.len(), |o| o.end_above) - 1;
            if end > line {
                ranges.push(FoldingRange {
                    start_line: to_u32(line),
                    end_line: to_u32(end),
                    ..FoldingRange::default()
                });
            }
        }
        match open.last_mut() {
            Some(top) if top.indent == Some(indent) => top.end_above = line,
            _ => open.push(Open {
                indent: Some(indent),
                end_above: line,
                line,
            }),
        }
    }
    ranges
}

/// The indentation width of `line`, or `None` if it is blank. Only spaces
/// and tabs count, as in VS Code's `computeIndentLevel`.
fn indent_level(line: &str) -> Option<usize> {
    let mut indent = 0;
    for b in line.bytes() {
        match b {
            b' ' => indent += 1,
            b'\t' => indent = indent - indent % TAB_SIZE + TAB_SIZE,
            _ => return Some(indent),
        }
    }
    None
}

enum Marker {
    Start,
    End,
}

/// Matches the folding markers of `language-configuration.json`:
/// `^\s*;\s*#?region\b` and `^\s*;\s*#?endregion\b`.
fn marker(line: &str) -> Option<Marker> {
    let rest = line.trim_start().strip_prefix(';')?.trim_start();
    let rest = rest.strip_prefix('#').unwrap_or(rest);
    let word_ends = |s: &str| {
        !s.chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    if rest.strip_prefix("region").is_some_and(word_ends) {
        Some(Marker::Start)
    } else if rest.strip_prefix("endregion").is_some_and(word_ends) {
        Some(Marker::End)
    } else {
        None
    }
}

fn to_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `(start, end, is_region)` of each range, for compact asserts.
    fn folds(text: &str) -> Vec<(u32, u32, bool)> {
        folding_ranges(text)
            .into_iter()
            .map(|r| {
                let region = r.kind == Some(FoldingRangeKind::Region);
                (r.start_line, r.end_line, region)
            })
            .collect()
    }

    #[test]
    fn function_excludes_trailing_comments_and_blank_lines() {
        let src = "@F\r\n\
                   A = 1\r\n\
                   RETURN 0\r\n\
                   \r\n\
                   ; about G\r\n\
                   @G\r\n\
                   B = 2\r\n";
        assert_eq!(folds(src), [(0, 2, false), (5, 6, false)]);
    }

    #[test]
    fn function_without_code_has_no_fold() {
        assert_eq!(folds("@F\n; nothing\n\n@G\n"), []);
    }

    #[test]
    fn function_ending_in_block() {
        let src = "@F\nIF 1\n  A = 1\nENDIF\n";
        assert_eq!(folds(src), [(0, 3, false), (1, 2, false)]);
    }

    #[test]
    fn function_wins_over_indentation_on_same_line() {
        // The indentation range of `@F` would include the indented comment.
        let src = "@F\n\tA = 1\n\t; trailing\n@G\n";
        assert_eq!(folds(src), [(0, 1, false)]);
    }

    #[test]
    fn indentation_includes_inner_blank_lines() {
        let src = "@F\n\tIF 1\n\t\tA = 1\n\n\t\tB = 2\n\n\tENDIF\n";
        assert_eq!(
            indent_ranges(&LineIndex::new(src).lines().collect::<Vec<_>>())
                .iter()
                .map(|r| (r.start_line, r.end_line))
                .collect::<Vec<_>>(),
            // The last range runs to the end of the document, blank lines
            // included, as in VS Code.
            [(1, 5), (0, 7)]
        );
    }

    #[test]
    fn single_deeper_line_folds_into_the_line_above() {
        assert_eq!(folds("@F\nA\n B\nC\n"), [(0, 3, false), (1, 2, false)]);
    }

    #[test]
    fn region_markers() {
        let src = "; region Things\n@F\nA = 1\n;#endregion\n; regionx\n";
        assert_eq!(folds(src), [(0, 3, true), (1, 2, false)]);
    }

    #[test]
    fn unmatched_markers_are_ordinary_lines() {
        assert_eq!(folds(";region\n@F\nA = 1\n"), [(1, 2, false)]);
        assert_eq!(folds("@F\nA = 1\n;endregion\n"), [(0, 1, false)]);
    }

    #[test]
    fn tabs_and_spaces() {
        // A tab reaches the next multiple of four, so it equals four spaces.
        let lines = ["X", "\tA", "    B", "  C", "Y"];
        assert_eq!(
            indent_ranges(&lines)
                .iter()
                .map(|r| (r.start_line, r.end_line))
                .collect::<Vec<_>>(),
            [(0, 3)]
        );
    }
}
