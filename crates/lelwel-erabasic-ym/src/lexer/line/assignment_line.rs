use crate::lexer::Token;
use crate::lexer::cursor::Cursor;

/// Tracks whether the current line still looks like the head of an assignment
/// statement (`VAR (':' INDEX)*`), so that the lexer can decide whether a
/// following `=` / `==` starts a deferred right-hand side.
///
/// For `=` and `==`, the way the right-hand side must be tokenized depends on
/// the type of the destination variable (an integer variable takes an
/// ordinary expression, a string variable takes a FORM string), which is not
/// known at lexing time. Such a right-hand side is therefore emitted as a
/// single [`Token::AssignRhs`] and tokenized later, once the type is resolved.
/// All other assignment operators (`'=`, `+=`, `++`, ...) take an ordinary
/// expression regardless of the type, so they are lexed as usual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AssignHead {
    /// At the beginning of a statement (only inline whitespace and `;!;` /
    /// `;#;` have been seen).
    LineStart,
    /// Right after the variable name or an index term; expects `:` or an
    /// assignment operator.
    AfterTerm,
    /// Right after `:`; expects an index term.
    AfterColon,
    /// Right after an identifier index term; expects `(` (a function call),
    /// `:` or an assignment operator.
    AfterIndexIdentifier,
    /// Inside a parenthesized index term or a function call's arguments,
    /// with the nesting depth.
    InParen(u32),
    /// The line is not an assignment (or its operator was already handled).
    NotAssign,
}

impl AssignHead {
    /// Whether an `=` / `==` here is an assignment operator.
    pub(super) fn is_after_term(self) -> bool {
        matches!(self, Self::AfterTerm | Self::AfterIndexIdentifier)
    }

    /// Returns the state after `token`.
    ///
    /// `Whitespace` and the line continuation tokens never change the state,
    /// `LineTerminator` always resets it to [`AssignHead::LineStart`], and a
    /// lexer error (`Error`) always makes it [`AssignHead::NotAssign`]. An
    /// `=` / `==` seen in [`AssignHead::AfterTerm`] is where the caller defers
    /// the rest of the line; the state after it is [`AssignHead::NotAssign`].
    pub(super) fn next(self, token: &Token) -> Self {
        use AssignHead::*;
        match token {
            Token::LineTerminator => return LineStart,
            // only a lexer error produces `Token::Error`
            Token::Error => return NotAssign,
            Token::Whitespace
            | Token::ContinuationOpen
            | Token::ContinuationBreak
            | Token::ContinuationClose => return self,
            _ => {}
        }
        match self {
            LineStart => match token {
                // `;!;` / `;#;` prefix the statement that follows them
                Token::NotCommentMarker | Token::DebugCommentMarker => LineStart,
                Token::Identifier => AfterTerm,
                _ => NotAssign,
            },
            AfterTerm => match token {
                Token::Colon => AfterColon,
                _ => NotAssign,
            },
            AfterIndexIdentifier => match token {
                Token::Colon => AfterColon,
                Token::LPar => InParen(1),
                _ => NotAssign,
            },
            AfterColon => match token {
                Token::Identifier => AfterIndexIdentifier,
                Token::DecimalConst
                | Token::HexConst
                | Token::BinaryConst
                | Token::ScaledPowerOfTwoConst
                | Token::ExponentIntegerConst => AfterTerm,
                // `lex_rename_ref` consumes the whole `[[…]]` right after
                // the `[[` token, so the term is already complete
                Token::LBrak2 => AfterTerm,
                Token::LPar => InParen(1),
                _ => NotAssign,
            },
            InParen(depth) => match token {
                Token::LPar => InParen(depth + 1),
                Token::RPar if depth == 1 => AfterTerm,
                Token::RPar => InParen(depth - 1),
                _ => InParen(depth),
            },
            NotAssign => NotAssign,
        }
    }
}

/// Lexes the right-hand side of an `=` / `==` assignment, right after the
/// operator was pushed.
///
/// Leading inline whitespace becomes a `Token::Whitespace`, and everything else
/// up to the end of the logical line (including any `;`)
/// becomes a single `Token::AssignRhs`. Nothing is emitted for an empty
/// right-hand side. Inside a line continuation block, leading line breaks
/// become `Token::ContinuationBreak` and the rest may span physical lines.
///
/// ```text
/// S = aaa%S% ;x   →  ..., Eq, Whitespace("␣"), AssignRhs("aaa%S% ;x")
/// S =             →  ..., Eq
/// ```
pub(super) fn lex_assign_rhs(cur: &mut Cursor<'_, '_>) {
    cur.bump_leading_trivia();
    if !cur.at_eol() {
        cur.bump_token(Token::AssignRhs, cur.rest().len());
    }
}
