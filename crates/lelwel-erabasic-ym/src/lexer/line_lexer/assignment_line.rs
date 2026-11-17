use crate::lexer::whitespace;
use crate::lexer::{Token, TokenSink};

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
pub(in crate::lexer) enum AssignHead {
    /// At the beginning of a line (only inline whitespace has been seen).
    LineStart,
    /// Right after the variable name or an index term; expects `:` or an
    /// assignment operator.
    AfterTerm,
    /// Right after `:`; expects an index term.
    AfterColon,
    /// Inside a parenthesized index term, with the nesting depth.
    InParen(u32),
    /// The line is not an assignment (or its operator was already handled).
    NotAssign,
}

impl AssignHead {
    /// Returns the state after `token`.
    ///
    /// `Whitespace` and the line continuation tokens never change the state
    /// and `LineTerminator` always resets it to [`AssignHead::LineStart`]. An `=` / `==` seen in
    /// [`AssignHead::AfterTerm`] is where the caller defers the rest of the
    /// line; the state after it is [`AssignHead::NotAssign`].
    pub(in crate::lexer) fn next(self, token: &Token) -> Self {
        use AssignHead::*;
        match token {
            Token::LineTerminator => return LineStart,
            Token::Whitespace
            | Token::ContinuationOpen
            | Token::ContinuationBreak
            | Token::ContinuationClose => return self,
            _ => {}
        }
        match self {
            LineStart => match token {
                // `ARG:0` / `ARGS:0` are single tokens
                Token::Identifier | Token::Argument | Token::ArgumentString => AfterTerm,
                _ => NotAssign,
            },
            AfterTerm => match token {
                Token::Colon => AfterColon,
                _ => NotAssign,
            },
            AfterColon => match token {
                Token::Identifier
                | Token::DecimalConst
                | Token::HexConst
                | Token::BinaryConst
                | Token::ScaledPowerOfTwoConst
                | Token::ExponentIntegerConst => AfterTerm,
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

/// Tokenizes the right-hand side of an `=` / `==` assignment.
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
///
/// # Arguments
///
/// * `out` - Sink that receives the produced tokens and their spans.
/// * `line` - Text from immediately after the operator up to the end of the
///   logical line.
/// * `start` - Absolute byte offset of `line` within the source.
pub(in crate::lexer) fn push_assign_rhs_tail(out: &mut TokenSink, line: &str, start: usize) {
    let lead = whitespace::trivia_len(line);
    let body = &line[lead..];
    let body_start = start + lead;

    whitespace::push_trivia(out, &line[..lead], start);
    if !body.is_empty() {
        out.push(Token::AssignRhs, body_start..start + line.len());
    }
}
