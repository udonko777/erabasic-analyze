use crate::lexer::{Token, TokenSink};

/// Tokenizes the tail of a rename reference after `[[`.
///
/// Everything up to the nearest `]]` is raw text (`Token::RawString`, which
/// may be empty), followed by `Token::RBrak2`. Rename references inside raw
/// strings or string literals are not handled.
///
/// ```text
/// [[foo]]   →  LBrak2, RawString("foo"), RBrak2
/// [[]]      →  LBrak2, RawString(""), RBrak2
/// [[a]]]    →  LBrak2, RawString("a"), RBrak2, RBrak
/// ```
///
/// # Arguments
///
/// * `out` - Sink that receives the produced tokens and their spans.
/// * `rest` - Text from immediately after the `[[` token up to the end of the
///   logical line.
/// * `start` - Absolute byte offset of `rest` within the source.
///
/// # Returns
///
/// The number of bytes of `rest` consumed, or `None` (with nothing pushed)
/// if there is no closing `]]`.
pub(in crate::lexer) fn push_rename_ref_tail(
    out: &mut TokenSink,
    rest: &str,
    start: usize,
) -> Option<usize> {
    let close = rest.find("]]")?;
    let mut out = out.at(start);
    out.push_rel(Token::RawString, 0..close);
    out.push_rel(Token::RBrak2, close..close + 2);
    Some(close + 2)
}
