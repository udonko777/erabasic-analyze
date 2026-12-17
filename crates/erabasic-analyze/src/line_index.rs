//! Conversion from byte offsets (as used by the parser) to line and column
//! numbers.
//!
//! Line terminators are `\n`, `\r\n` and `\r`, as editors count them.
//! Columns are counted in the [`ColumnUnit`] the caller asks for: front-ends
//! disagree on it (LSP counts UTF-16 code units, a terminal characters).

use std::ops::Range;

/// The line starts of a text, to look up the line and column of an offset.
pub struct LineIndex<'a> {
    text: &'a str,
    /// Byte offset at which each line starts. Always begins with `0`.
    line_starts: Vec<usize>,
}

/// What a column counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnUnit {
    /// Unicode scalar values (`char`s).
    Char,
    /// UTF-16 code units, as LSP counts them by default.
    Utf16,
}

/// A 0-based line and column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineCol {
    pub line: usize,
    pub col: usize,
}

impl<'a> LineIndex<'a> {
    pub fn new(text: &'a str) -> Self {
        let bytes = text.as_bytes();
        let mut line_starts = vec![0];
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'\n' => line_starts.push(i + 1),
                b'\r' if bytes.get(i + 1) == Some(&b'\n') => {
                    line_starts.push(i + 2);
                    i += 1;
                }
                b'\r' => line_starts.push(i + 1),
                _ => {}
            }
            i += 1;
        }
        Self { text, line_starts }
    }

    /// The indexed text.
    pub fn text(&self) -> &'a str {
        self.text
    }

    /// The line and column of a byte offset, the column counted in `unit`.
    ///
    /// Offsets past the end are clamped to the end, and offsets that fall
    /// inside a multi-byte character are moved back to its start.
    pub fn line_col(&self, offset: usize, unit: ColumnUnit) -> LineCol {
        let mut offset = offset.min(self.text.len());
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        let line = self.line_starts.partition_point(|&start| start <= offset) - 1;
        let before = self.text[self.line_starts[line]..offset].chars();
        let col = match unit {
            ColumnUnit::Char => before.count(),
            ColumnUnit::Utf16 => before.map(char::len_utf16).sum(),
        };
        LineCol { line, col }
    }

    /// The text of each line, without its terminator. A trailing terminator
    /// yields a final empty line, as editors count it.
    pub fn lines(&self) -> impl Iterator<Item = &'a str> + '_ {
        let text = self.text;
        (0..self.line_starts.len())
            .map(move |line| text[self.line_range(line)].trim_end_matches(['\r', '\n']))
    }

    /// The byte range of `line`, including its terminator.
    fn line_range(&self, line: usize) -> Range<usize> {
        let end = self
            .line_starts
            .get(line + 1)
            .map_or(self.text.len(), |&next| next);
        self.line_starts[line]..end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(text: &str, offset: usize, unit: ColumnUnit) -> (usize, usize) {
        let p = LineIndex::new(text).line_col(offset, unit);
        (p.line, p.col)
    }

    #[test]
    fn ascii_lines() {
        let text = "ab\ncd\n";
        for (offset, expected) in [
            (0, (0, 0)),
            (2, (0, 2)),
            (3, (1, 0)),
            (4, (1, 1)),
            (6, (2, 0)),
        ] {
            assert_eq!(pos(text, offset, ColumnUnit::Char), expected, "{offset}");
        }
    }

    #[test]
    fn line_terminators() {
        let text = "a\r\nb\rc\nd";
        assert_eq!(pos(text, 1, ColumnUnit::Char), (0, 1)); // before "\r\n"
        assert_eq!(pos(text, 3, ColumnUnit::Char), (1, 0)); // "b"
        assert_eq!(pos(text, 5, ColumnUnit::Char), (2, 0)); // "c"
        assert_eq!(pos(text, 7, ColumnUnit::Char), (3, 0)); // "d"
    }

    #[test]
    fn column_units() {
        // "あ" is 3 bytes / 1 char / 1 UTF-16 unit;
        // "𠮷" is 4 bytes / 1 char / 2 UTF-16 units.
        let text = "あ𠮷x";
        assert_eq!(pos(text, 3, ColumnUnit::Utf16), (0, 1));
        assert_eq!(pos(text, 7, ColumnUnit::Utf16), (0, 3));
        assert_eq!(pos(text, 8, ColumnUnit::Utf16), (0, 4));
        assert_eq!(pos(text, 7, ColumnUnit::Char), (0, 2));
        assert_eq!(pos(text, 8, ColumnUnit::Char), (0, 3));
    }

    #[test]
    fn clamps_out_of_range_and_mid_char() {
        let text = "あ";
        assert_eq!(pos(text, 1, ColumnUnit::Char), (0, 0));
        assert_eq!(pos(text, 100, ColumnUnit::Char), (0, 1));
    }

    #[test]
    fn lines_without_terminators() {
        let index = LineIndex::new("a\r\nb\rc\n");
        assert_eq!(index.lines().collect::<Vec<_>>(), ["a", "b", "c", ""]);
    }
}
