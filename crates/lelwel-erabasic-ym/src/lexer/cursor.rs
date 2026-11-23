//! The position in a logical line and the primitives every lexer mode
//! builds on.

use std::ops::Range;

use logos::Lexer;

use crate::lexer::error::LexerError;
use crate::lexer::token::Token;
use crate::lexer::whitespace;
use crate::model::diagnostic::Diagnostic;

mod sink;

pub(super) use sink::TokenSink;

/// The main lexer over one logical line, together with where its tokens and
/// diagnostics go.
///
/// Every mode (the line lexer and the FORM lexer) consumes the input and
/// pushes tokens only through this, so spans are always absolute offsets
/// into the source.
#[derive(Debug)]
pub(super) struct Cursor<'a, 's> {
    lex: &'a mut Lexer<'s, Token>,
    out: &'a mut TokenSink,
    diags: &'a mut Vec<Diagnostic<()>>,
}

impl<'a, 's> Cursor<'a, 's> {
    pub(super) fn new(
        lex: &'a mut Lexer<'s, Token>,
        out: &'a mut TokenSink,
        diags: &'a mut Vec<Diagnostic<()>>,
    ) -> Self {
        Self { lex, out, diags }
    }

    /// A shorter-lived cursor at the same position, e.g. to hand to a
    /// lexer mode that takes the cursor by value.
    pub(super) fn reborrow(&mut self) -> Cursor<'_, 's> {
        Cursor {
            lex: self.lex,
            out: self.out,
            diags: self.diags,
        }
    }

    /// Absolute offset of the next character to be lexed.
    pub(super) fn pos(&self) -> usize {
        self.lex.span().end
    }

    /// The rest of the logical line.
    pub(super) fn rest(&self) -> &'s str {
        self.lex.remainder()
    }

    /// Whether the cursor is at the end of the logical line.
    pub(super) fn at_eol(&self) -> bool {
        self.rest().is_empty()
    }

    /// Consumes the next `len` bytes without pushing a token.
    ///
    /// The skipped bytes are covered by no token, so the caller must push one
    /// for them later (e.g. FORM text accumulates characters and emits them
    /// as one [`Token::RawString`] with [`Self::push_since`]). Otherwise the
    /// bytes silently disappear from the token stream. Prefer
    /// [`Self::bump_token`] or [`Self::bump_trivia`].
    pub(super) fn skip_untracked(&mut self, len: usize) {
        self.lex.bump(len);
    }

    /// Lexes the next token with the main lexer and pushes it. A lexer error
    /// is reported and pushed as [`Token::Error`].
    pub(super) fn lex_next(&mut self) -> Option<Token> {
        self.lex_next_as(|token, _| token)
    }

    /// Like [`Self::lex_next`], but `classify` decides the kind of the token
    /// from the kind and text the main lexer gave it, before it is pushed.
    pub(super) fn lex_next_as(
        &mut self,
        classify: impl FnOnce(Token, &str) -> Token,
    ) -> Option<Token> {
        let result = self.lex.next()?;
        let span = self.lex.span();
        let token = match result {
            Ok(token) => classify(token, self.lex.slice()),
            Err(err) => {
                self.error(err, span.clone());
                Token::Error
            }
        };
        self.out.push(token, span);
        Some(token)
    }

    /// Pushes `token` covering the next `len` bytes and consumes them.
    pub(super) fn bump_token(&mut self, token: Token, len: usize) {
        debug_assert!(len <= self.rest().len(), "bump past the end of the line");
        let start = self.pos();
        self.out.push(token, start..start + len);
        self.lex.bump(len);
    }

    /// Consumes the next `len` bytes, which must be whitespace or line
    /// breaks, pushing them as trivia tokens.
    pub(super) fn bump_trivia(&mut self, len: usize) {
        let start = self.pos();
        self.out.push_trivia(&self.rest()[..len], start);
        self.lex.bump(len);
    }

    /// Consumes the separator right after a command (a single whitespace
    /// character, or a line break inside a continuation block) as trivia,
    /// if any.
    pub(super) fn bump_separator(&mut self) {
        self.bump_trivia(whitespace::separator_len(self.rest()));
    }

    /// Consumes all leading whitespace and line breaks as trivia.
    pub(super) fn bump_leading_trivia(&mut self) {
        self.bump_trivia(whitespace::trivia_len(self.rest()));
    }

    /// Pushes a zero-width `token` at the current position.
    pub(super) fn synthetic(&mut self, token: Token) {
        let at = self.pos();
        self.out.push(token, at..at);
    }

    /// Pushes `token` covering the bytes already consumed from `start` to the
    /// current position, without consuming anything. This is the
    /// counterpart of [`Self::skip_untracked`].
    pub(super) fn push_since(&mut self, start: usize, token: Token) {
        let end = self.pos();
        debug_assert!(start <= end, "`start` is ahead of the cursor");
        self.out.push(token, start..end);
    }

    pub(super) fn error(&mut self, err: LexerError, span: Range<usize>) {
        self.diags.push(err.into_diagnostic(span));
    }
}
