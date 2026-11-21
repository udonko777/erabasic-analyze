use std::ops::Range;

use crate::lexer::Token;

/// Collects the tokens produced by the lexer together with their spans.
#[derive(Default, Debug)]
pub(super) struct TokenSink {
    tokens: Vec<Token>,
    spans: Vec<Range<usize>>,
}

impl TokenSink {
    pub(super) fn push(&mut self, token: Token, span: Range<usize>) {
        self.tokens.push(token);
        self.spans.push(span);
    }

    /// The most recently pushed token, if any.
    pub(super) fn last_token(&self) -> Option<Token> {
        self.tokens.last().copied()
    }

    /// Replaces the most recently pushed token with `token`, keeping its
    /// span, and returns that span.
    ///
    /// # Panics
    ///
    /// Panics if nothing has been pushed yet.
    pub(super) fn replace_last(&mut self, token: Token) -> Range<usize> {
        let last = self.tokens.last_mut().expect("no token to replace");
        *last = token;
        self.spans.last().unwrap().clone()
    }

    /// Returns the collected tokens and their spans.
    pub(super) fn into_parts(self) -> (Vec<Token>, Vec<Range<usize>>) {
        (self.tokens, self.spans)
    }
}
