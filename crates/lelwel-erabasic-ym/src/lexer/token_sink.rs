use std::ops::Range;

use crate::lexer::Token;

/// Collects the tokens produced by the lexer together with their spans.
#[derive(Default, Debug)]
pub(super) struct TokenSink {
    pub(super) tokens: Vec<Token>,
    pub(super) spans: Vec<Range<usize>>,
}

impl TokenSink {
    pub(super) fn push(&mut self, token: Token, span: Range<usize>) {
        self.tokens.push(token);
        self.spans.push(span);
    }
}
