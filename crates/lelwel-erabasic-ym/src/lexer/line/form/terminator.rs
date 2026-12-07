//! Terminators of FORM text and embedded expressions, and the constructs
//! that can start inside FORM text.

use crate::lexer::Token;

/// Characters terminating a FORM text (Emuera's `FormStrEndWith`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FormEnd {
    /// Up to the end of the line (`PRINTFORM`, string assignment).
    Eol,
    /// Body of `@"…"`, terminated by `"`.
    DoubleQuote,
    /// True branch of `\@ cond ? … # … \@`, terminated by `#` (or `\@`).
    Hash,
    /// False branch of `\@ cond ? … # … \@`, terminated by `\@`.
    YenAt,
    /// Function name of `CALLFORM` and friends, terminated by `(`, `[`, `,`
    /// or `;` (Emuera's `LeftParenthesis_Bracket_Comma_Semicolon`).
    CallName,
    /// An argument of `RETURNFORM`, terminated by `,`.
    Comma,
}

/// What stopped `FormLexer::form`. The terminator itself is not consumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FormStop {
    /// End of the logical line or end of input.
    Eol,
    /// `"` (only with [`FormEnd::DoubleQuote`]).
    DoubleQuote,
    /// `#` (only with [`FormEnd::Hash`]).
    Hash,
    /// `\@` (only with [`FormEnd::Hash`] / [`FormEnd::YenAt`]).
    YenAt,
    /// `(`, `[`, `,` or `;` (only with [`FormEnd::CallName`]).
    CallName,
    /// `,` (only with [`FormEnd::Comma`]).
    Comma,
}

impl FormEnd {
    /// Returns the terminator `rest` (the rest of the logical line) starts
    /// with, if any.
    pub(super) fn stop_at(self, rest: &str) -> Option<FormStop> {
        if rest.is_empty() {
            return Some(FormStop::Eol);
        }
        match self {
            FormEnd::Eol => None,
            FormEnd::DoubleQuote => rest.starts_with('"').then_some(FormStop::DoubleQuote),
            FormEnd::Hash if rest.starts_with('#') => Some(FormStop::Hash),
            FormEnd::Hash | FormEnd::YenAt => rest.starts_with("\\@").then_some(FormStop::YenAt),
            FormEnd::CallName => rest
                .starts_with(['(', '[', ',', ';'])
                .then_some(FormStop::CallName),
            FormEnd::Comma => rest.starts_with(',').then_some(FormStop::Comma),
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
            ExprEnd::RBrace => Token::FormBraceClose,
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
