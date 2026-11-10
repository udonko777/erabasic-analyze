/// Inline whitespace that may appear within a line (excludes line terminators).
pub fn is_inline_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\x0C' | '\u{00A0}' | '\u{3000}')
}
