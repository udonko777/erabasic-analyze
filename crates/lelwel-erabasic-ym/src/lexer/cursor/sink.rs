use std::ops::Range;

use crate::lexer::Token;

/// Collects the tokens produced by the lexer together with their spans.
#[derive(Default, Debug)]
pub(in crate::lexer) struct TokenSink {
    tokens: Vec<Token>,
    spans: Vec<Range<usize>>,
}

impl TokenSink {
    pub(in crate::lexer) fn push(&mut self, token: Token, span: Range<usize>) {
        self.tokens.push(token);
        self.spans.push(span);
    }

    /// Pushes whitespace and line breaks in `text` (starting at `start`) as
    /// [`Token::Whitespace`] and [`Token::ContinuationBreak`] tokens.
    ///
    /// `text` must only contain whitespace; line breaks can only appear inside
    /// a continuation block.
    pub(in crate::lexer) fn push_trivia(&mut self, text: &str, start: usize) {
        let mut run_start = 0;
        let mut chars = text.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            let len = match c {
                '\n' => 1,
                '\r' if chars.peek().is_some_and(|&(_, c)| c == '\n') => {
                    chars.next();
                    2
                }
                _ => continue,
            };
            if i > run_start {
                self.push(Token::Whitespace, start + run_start..start + i);
            }
            self.push(Token::ContinuationBreak, start + i..start + i + len);
            run_start = i + len;
        }
        if text.len() > run_start {
            self.push(Token::Whitespace, start + run_start..start + text.len());
        }
    }

    /// The most recently pushed token, if any.
    pub(in crate::lexer) fn last_token(&self) -> Option<Token> {
        self.tokens.last().copied()
    }

    /// Returns the collected tokens and their spans.
    pub(in crate::lexer) fn into_parts(self) -> (Vec<Token>, Vec<Range<usize>>) {
        (self.tokens, self.spans)
    }
}
