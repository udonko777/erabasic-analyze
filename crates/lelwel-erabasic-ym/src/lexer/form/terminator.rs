//! Terminators of FORM text and embedded expressions, and the constructs
//! that can start inside FORM text.

use crate::lexer::Token;

/// Characters terminating a FORM text (Emuera's `FormStrEndWith`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormEnd {
    /// Up to the end of the line (`PRINTFORM`, string assignment).
    Eol,
    /// Body of `@"…"`, terminated by `"`.
    DoubleQuote,
    /// True branch of `\@ cond ? … # … \@`, terminated by `#` (or `\@`).
    Sharp,
    /// False branch of `\@ cond ? … # … \@`, terminated by `\@`.
    YenAt,
}

/// What stopped `FormLexer::form`. The terminator itself is not consumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FormStop {
    /// Line terminator or end of input.
    Eol,
    /// `"` (only with [`FormEnd::DoubleQuote`]).
    DoubleQuote,
    /// `#` (only with [`FormEnd::Sharp`]).
    Sharp,
    /// `\@` (only with [`FormEnd::Sharp`] / [`FormEnd::YenAt`]).
    YenAt,
}

impl FormEnd {
    /// Returns the terminator `rest` starts with, if any.
    pub(super) fn stop_at(self, rest: &str) -> Option<FormStop> {
        if at_eol(rest) {
            return Some(FormStop::Eol);
        }
        match self {
            FormEnd::Eol => None,
            FormEnd::DoubleQuote => rest.starts_with('"').then_some(FormStop::DoubleQuote),
            FormEnd::Sharp if rest.starts_with('#') => Some(FormStop::Sharp),
            FormEnd::Sharp | FormEnd::YenAt => rest.starts_with("\\@").then_some(FormStop::YenAt),
        }
    }
}

/// Characters terminating an embedded expression (Emuera's `LexEndWith`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExprEnd {
    /// `%…%` in FORM text; `%` at parenthesis depth 0.
    Percent,
    /// `{…}` in FORM text; `}` at any depth.
    RBrace,
    /// Condition of `\@ cond ? …`; `?` at parenthesis depth 0.
    Question,
}

impl ExprEnd {
    pub(super) fn terminates(self, rest: &str, depth: i32) -> bool {
        match self {
            ExprEnd::Percent => depth == 0 && rest.starts_with('%'),
            ExprEnd::Question => depth == 0 && rest.starts_with('?'),
            ExprEnd::RBrace => rest.starts_with('}'),
        }
    }

    pub(super) fn close_token(self) -> Token {
        match self {
            ExprEnd::Percent => Token::FormPercentClose,
            ExprEnd::RBrace => Token::FormRightBrace,
            ExprEnd::Question => Token::YenAtQuest,
        }
    }
}

/// Non-literal constructs that can start inside FORM text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FormSpecial {
    /// `%expr%`
    Percent,
    /// `{expr}`
    Brace,
    /// `\@ cond ? … # … \@`
    YenAt,
    /// `***`, `+++`, `===`, `///`, `$$$`
    TripleSigil,
}

impl FormSpecial {
    pub(super) fn at(rest: &str) -> Option<Self> {
        match rest.as_bytes() {
            [b'%', ..] => Some(Self::Percent),
            [b'{', ..] => Some(Self::Brace),
            [b'\\', b'@', ..] => Some(Self::YenAt),
            // TODO: Emuera ignores them when `SystemIgnoreTripleSymbol` is set
            [c @ (b'*' | b'+' | b'=' | b'/' | b'$'), c2, c3, ..] if c == c2 && c == c3 => {
                Some(Self::TripleSigil)
            }
            _ => None,
        }
    }
}

pub(super) fn at_eol(rest: &str) -> bool {
    rest.is_empty() || rest.starts_with(['\r', '\n'])
}
