//! Conversion from byte offsets (as used by the parser) to LSP positions.
//!
//! LSP positions are `(line, character)` pairs where `character` counts
//! UTF-16 code units by default. Line terminators are `\n`, `\r\n` and `\r`.

use tower_lsp_server::ls_types::{Position, Range};

pub(crate) struct LineIndex<'a> {
    text: &'a str,
    /// Byte offset at which each line starts. Always begins with `0`.
    line_starts: Vec<usize>,
}

impl<'a> LineIndex<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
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

    /// Converts a byte offset into an LSP position.
    ///
    /// Offsets past the end are clamped to the end, and offsets that fall
    /// inside a multi-byte character are moved back to its start.
    pub(crate) fn position(&self, offset: usize) -> Position {
        let mut offset = offset.min(self.text.len());
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        let line = self.line_starts.partition_point(|&start| start <= offset) - 1;
        let start = self.line_starts[line];
        let character: usize = self.text[start..offset].chars().map(char::len_utf16).sum();
        Position::new(to_u32(line), to_u32(character))
    }

    pub(crate) fn range(&self, span: std::ops::Range<usize>) -> Range {
        Range::new(self.position(span.start), self.position(span.end))
    }

    /// The text of each line, without its terminator. A trailing terminator
    /// yields a final empty line, as editors count it.
    pub(crate) fn lines(&self) -> impl Iterator<Item = &'a str> + '_ {
        let text = self.text;
        self.line_starts.iter().enumerate().map(move |(i, &start)| {
            let end = self.line_starts.get(i + 1).map_or(text.len(), |&next| next);
            text[start..end].trim_end_matches(['\r', '\n'])
        })
    }
}

fn to_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(text: &str, offset: usize) -> (u32, u32) {
        let p = LineIndex::new(text).position(offset);
        (p.line, p.character)
    }

    #[test]
    fn ascii_lines() {
        let text = "ab\ncd\n";
        assert_eq!(pos(text, 0), (0, 0));
        assert_eq!(pos(text, 2), (0, 2));
        assert_eq!(pos(text, 3), (1, 0));
        assert_eq!(pos(text, 4), (1, 1));
        assert_eq!(pos(text, 6), (2, 0));
    }

    #[test]
    fn line_terminators() {
        let text = "a\r\nb\rc\nd";
        assert_eq!(pos(text, 1), (0, 1)); // before "\r\n"
        assert_eq!(pos(text, 3), (1, 0)); // "b"
        assert_eq!(pos(text, 5), (2, 0)); // "c"
        assert_eq!(pos(text, 7), (3, 0)); // "d"
    }

    #[test]
    fn utf16_columns() {
        // "あ" is 3 bytes / 1 UTF-16 unit; "𠮷" is 4 bytes / 2 UTF-16 units.
        let text = "あ𠮷x";
        assert_eq!(pos(text, 3), (0, 1));
        assert_eq!(pos(text, 7), (0, 3));
        assert_eq!(pos(text, 8), (0, 4));
    }

    #[test]
    fn clamps_out_of_range_and_mid_char() {
        let text = "あ";
        assert_eq!(pos(text, 1), (0, 0));
        assert_eq!(pos(text, 100), (0, 1));
    }
}
