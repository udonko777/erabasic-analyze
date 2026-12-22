//! `textDocument/foldingRange`: functions, control structures, indentation
//! and `; region` markers.
//!
//! Once a language server provides folding ranges, VS Code stops computing
//! its own indentation-based ranges for the document. Those, together with
//! the `; region` / `; endregion` markers from `language-configuration.json`
//! that it evaluates along with them, are therefore recomputed here with the
//! same algorithm, so that providing function folds takes nothing away.

use erabasic_analyze::ast::{
    AstNode, ControlStructure, Definition, File, InnerDefinitionKind, StructureBody,
};
use erabasic_analyze::line_index::LineIndex;
use tower_lsp_server::ls_types::{FoldingRange, FoldingRangeKind};

use crate::line_index;

/// The tab width used to compare indentation. The request does not carry
/// the editor's setting; it only matters for lines that mix tabs and spaces.
const TAB_SIZE: usize = 4;

/// Parses `text` and returns its folding ranges, sorted by start line.
pub(crate) fn folding_ranges(text: &str) -> Vec<FoldingRange> {
    let index = LineIndex::new(text);
    let lines: Vec<&str> = index.lines().collect();

    let parse = erabasic_analyze::parse(text);
    let file = File::root(parse.cst());

    // The ranges from the AST come first so that they win over an
    // indentation range starting on the same line (see the dedup below).
    let mut ranges = function_ranges(file, &index);
    ranges.extend(structure_ranges(file, &index));
    ranges.extend(indent_ranges(&lines));
    // Stable: on equal start lines the AST range stays in front.
    ranges.sort_by_key(|r| r.start_line);
    // A client can show only one fold per start line.
    ranges.dedup_by_key(|r| r.start_line);
    ranges
}

/// One range per function, from its `@` line to its last line of code.
fn function_ranges(file: File<'_>, index: &LineIndex<'_>) -> Vec<FoldingRange> {
    file.definitions()
        .filter_map(|def| match def {
            Definition::Function(f) => {
                let start = line_index::position(index, f.span().start).line;
                let content = f.body()?.content_span()?;
                // The span ends after the line terminator of the last line;
                // its last byte is still on that line.
                let end = line_index::position(index, content.end.saturating_sub(1)).line;
                fold(start, end)
            }
            Definition::Inner(_) => None,
        })
        .collect()
}

/// Ranges for the control structures, nested ones included.
///
/// A block folds from its head line to the last line of its body, so the
/// line that ends it (`ENDIF`, `REND`, `LOOP cond`, ...) stays visible. A
/// block with several branches (`IF` / `ELSEIF` / `ELSE`, `CASE`) folds
/// each branch on its own; `SELECTCASE` also folds as a whole, up to the
/// end of its last branch. `SIF` folds over the line it guards.
fn structure_ranges(file: File<'_>, index: &LineIndex<'_>) -> Vec<FoldingRange> {
    let mut w = StructureWalker {
        index,
        ranges: Vec::new(),
    };
    for def in file.definitions() {
        match def {
            Definition::Function(f) => {
                if let Some(body) = f.body() {
                    body.inner_definitions()
                        .for_each(|item| w.inner_definition(item));
                }
            }
            Definition::Inner(item) => w.inner_definition(item),
        }
    }
    w.ranges
}

struct StructureWalker<'a> {
    index: &'a LineIndex<'a>,
    ranges: Vec<FoldingRange>,
}

impl StructureWalker<'_> {
    fn inner_definition(&mut self, item: InnerDefinitionKind<'_>) {
        match item {
            InnerDefinitionKind::ControlStructure(c) => self.control_structure(c),
            InnerDefinitionKind::MarkedLine(m) => {
                if let Some(line) = m.line() {
                    self.inner_definition(line);
                }
            }
            InnerDefinitionKind::PreProcessor(_)
            | InnerDefinitionKind::ReturnStatement(_)
            | InnerDefinitionKind::AssignmentStatement(_)
            | InnerDefinitionKind::CommandOthers(_)
            | InnerDefinitionKind::Error(_) => {}
        }
    }

    fn control_structure(&mut self, c: ControlStructure<'_>) {
        match c {
            ControlStructure::SingleLineIf(s) => {
                let end = s.span().end;
                self.push(s.span().start, end.saturating_sub(1));
                if let Some(line) = s.body().and_then(|b| b.line()) {
                    self.inner_definition(line);
                }
            }
            ControlStructure::If(b) => {
                let if_ = b.if_branch().map(|br| (br.span().start, br.body()));
                let else_ifs = b.else_if_branches().map(|br| (br.span().start, br.body()));
                let else_ = b.else_branch().map(|br| (br.span().start, br.body()));
                for (start, body) in if_.into_iter().chain(else_ifs).chain(else_) {
                    self.body(start, body);
                }
            }
            ControlStructure::SelectCase(s) => {
                let cases = s.case_branches().map(|br| (br.span().start, br.body()));
                let case_else = s.case_else_branch().map(|br| (br.span().start, br.body()));
                let mut last = None;
                for (start, body) in cases.chain(case_else) {
                    last = self.body(start, body).or(last);
                }
                if let Some(end) = last {
                    self.push(s.span().start, end);
                }
            }
            ControlStructure::Repeat(b) => {
                self.body(b.span().start, b.body());
            }
            ControlStructure::ForNext(b) => {
                self.body(b.span().start, b.body());
            }
            ControlStructure::WhileWend(b) => {
                self.body(b.span().start, b.body());
            }
            ControlStructure::DoLoop(b) => {
                self.body(b.span().start, b.body());
            }
        }
    }

    /// Folds from the line of `start` to the last line of `body`, then
    /// walks the body. Returns the offset of the body's last byte, or
    /// `None` for an empty body.
    fn body(&mut self, start: usize, body: Option<StructureBody<'_>>) -> Option<usize> {
        let body = body?;
        let span = body.span();
        // An empty body is a zero-width node; a non-empty one ends with the
        // line terminator of its last line.
        let last = (!span.is_empty()).then(|| span.end - 1);
        if let Some(last) = last {
            self.push(start, last);
        }
        for item in body.inner_definitions() {
            self.inner_definition(item);
        }
        last
    }

    /// A range from the line of offset `start` to the line of offset `end`.
    fn push(&mut self, start: usize, end: usize) {
        let start = line_index::position(self.index, start).line;
        let end = line_index::position(self.index, end).line;
        self.ranges.extend(fold(start, end));
    }
}

/// A plain range from `start` to `end`, if it spans more than one line.
fn fold(start: u32, end: u32) -> Option<FoldingRange> {
    (end > start).then(|| FoldingRange {
        start_line: start,
        end_line: end,
        ..FoldingRange::default()
    })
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
    fn if_branches_fold_separately() {
        // Unindented, so every range comes from the AST.
        let src = "@F\nIF A\nX = 1\nELSEIF B\nX = 2\nX = 3\nELSE\nX = 4\nENDIF\n";
        assert_eq!(
            folds(src),
            [(0, 8, false), (1, 2, false), (3, 5, false), (6, 7, false)]
        );
    }

    #[test]
    fn select_case_folds_as_a_whole_and_per_case() {
        let src = "@F\n\
                   SELECTCASE A\n\
                   CASE 1\n\
                   X = 1\n\
                   CASE 2\n\
                   CASEELSE\n\
                   X = 3\n\
                   ENDSELECT\n";
        assert_eq!(
            folds(src),
            [(0, 7, false), (1, 6, false), (2, 3, false), (5, 6, false)]
        );
    }

    #[test]
    fn loops_and_nesting() {
        let src = "@F\n\
                   REPEAT 3\n\
                   FOR I, 0, 3\n\
                   WHILE 1\n\
                   DO\n\
                   X = 1\n\
                   LOOP X\n\
                   WEND\n\
                   NEXT\n\
                   REND\n";
        assert_eq!(
            folds(src),
            [
                (0, 9, false),
                (1, 8, false),
                (2, 7, false),
                (3, 6, false),
                (4, 5, false),
            ]
        );
    }

    #[test]
    fn empty_body_has_no_fold() {
        // The empty body is a zero-width node after the indentation of
        // `REND`, i.e. on the `REND` line.
        let src = "@F\nREPEAT 3\n    REND\nIF 1\nELSE\nENDIF\n";
        let parse = erabasic_analyze::parse(src);
        assert_eq!(
            structure_ranges(File::root(parse.cst()), &LineIndex::new(src)),
            []
        );
    }

    #[test]
    fn sif_folds_over_its_body() {
        let src = "@F\nSIF 1\n; skipped\nA = 1\nB = 2\n";
        assert_eq!(folds(src), [(0, 4, false), (1, 3, false)]);
    }

    #[test]
    fn structure_wins_over_indentation_on_same_line() {
        // The indentation range of `IF` would include the comment.
        let src = "@F\n\tIF 1\n\t\tA = 1\n\t\t; trailing\n\tELSE\n\t\tB = 2\n\tENDIF\n";
        assert_eq!(folds(src), [(0, 6, false), (1, 3, false), (4, 5, false)]);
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
