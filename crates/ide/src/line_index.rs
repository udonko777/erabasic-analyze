//! Conversion from byte offsets (as used by the parser) to LSP positions.
//!
//! LSP positions are `(line, character)` pairs where `character` counts
//! UTF-16 code units by default.

use erabasic_analyze::line_index::{ColumnUnit, LineIndex};
use tower_lsp_server::ls_types::{Position, Range};

/// LSP positions from a [`LineIndex`].
pub(crate) trait LspLineIndex {
    /// The LSP position of a byte offset (see [`LineIndex::line_col`]).
    fn position(&self, offset: usize) -> Position;

    fn range(&self, span: std::ops::Range<usize>) -> Range {
        Range::new(self.position(span.start), self.position(span.end))
    }
}

impl LspLineIndex for LineIndex<'_> {
    fn position(&self, offset: usize) -> Position {
        let lc = self.line_col(offset, ColumnUnit::Utf16);
        Position::new(to_u32(lc.line), to_u32(lc.col))
    }
}

fn to_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_positions() {
        // "𠮷" is 2 UTF-16 units.
        let index = LineIndex::new("a\n𠮷x");
        assert_eq!(index.position(6), Position::new(1, 2));
        assert_eq!(
            index.range(0..7),
            Range::new(Position::new(0, 0), Position::new(1, 3))
        );
    }
}
