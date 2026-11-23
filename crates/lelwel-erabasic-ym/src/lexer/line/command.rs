//! Commands that switch the lexer mode for the rest of their statement.
//!
//! The main lexer reads their names as ordinary [`Token::Identifier`]s; only
//! the identifier at the start of a statement is looked up here, as Emuera
//! looks up the first identifier of a line in its instruction table. Elsewhere
//! the same words are plain identifiers, e.g. the function call
//! `ENCODETOUNI(S, 0)` or the label in `GOTO ESCAPE`.

use logos::Logos;

use crate::lexer::Token;

#[derive(Logos, Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    #[regex(
        r"PRINTSINGLE[KD]?|PRINTPLAIN|PRINTL?C[KD]?|PRINT[KD]?[LW]?|DATA|CUSTOMDRAWLINE|SETCOLORBYNAME|SETBGCOLORBYNAME|STRLENU?|ESCAPE|DEBUGPRINTL?"
    )]
    RawString,
    #[regex(r"PRINTV[KD]?[LWN]?|PRINTSINGLEV[KD]?")]
    SQuoteLiteral,
    #[regex(
        r"(?x)
        PRINTSINGLEFORM(?:K|D)?|
        PRINTFORM(?:L?C)(?:K|D)?|
        PRINTFORM(?:K|D)?(?:L|W)?|
        DATAFORM|
        PRINTPLAINFORM|
        DRAWLINEFORM|
        REUSELASTLINE|
        STRLENFORMU?|
        ENCODETOUNI|
        THROW|
        DEBUGPRINTFORM|
        DEBUGPRINTFORML|
        PUTFORM
    "
    )]
    Form,
    #[regex(r"(?:TRYC?)?(?:CALL|JUMP|GOTO)FORMF?")]
    CallForm,
    #[regex(r"(?:TRYC?)?GOTO")]
    Goto,
}

/// Returns the command token for `name`, the text of an identifier at the
/// start of a statement, if the whole identifier is a command name.
pub(super) fn command_token(name: &str) -> Option<Token> {
    let mut lex = Command::lexer(name);
    let command = lex.next()?.ok()?;
    if lex.span() != (0..name.len()) {
        return None;
    }
    Some(match command {
        Command::RawString => Token::RawStringCommand,
        Command::SQuoteLiteral => Token::SQuoteLiteralCommand,
        Command::Form => Token::FormCommand,
        Command::CallForm => Token::CallFormCommand,
        Command::Goto => Token::GotoCommand,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_identifier_must_match() {
        assert_eq!(command_token("PRINTFORML"), Some(Token::FormCommand));
        assert_eq!(command_token("PRINTFORMLC"), Some(Token::FormCommand));
        assert_eq!(command_token("PRINTV"), Some(Token::SQuoteLiteralCommand));
        assert_eq!(command_token("DATA"), Some(Token::RawStringCommand));
        assert_eq!(command_token("DATAFORM"), Some(Token::FormCommand));
        assert_eq!(command_token("TRYCALLFORM"), Some(Token::CallFormCommand));
        assert_eq!(command_token("TRYCCALLFORM"), Some(Token::CallFormCommand));
        assert_eq!(command_token("TRYCJUMPFORM"), Some(Token::CallFormCommand));
        assert_eq!(command_token("TRYCGOTOFORM"), Some(Token::CallFormCommand));
        assert_eq!(command_token("CALLFORMF"), Some(Token::CallFormCommand));
        assert_eq!(command_token("GOTO"), Some(Token::GotoCommand));
        assert_eq!(command_token("TRYGOTO"), Some(Token::GotoCommand));
        assert_eq!(command_token("TRYCGOTO"), Some(Token::GotoCommand));
        assert_eq!(command_token("GOTOFORM"), Some(Token::CallFormCommand));
        assert_eq!(command_token("CGOTO"), None);
        assert_eq!(command_token("CCALLFORM"), None);
        assert_eq!(command_token("PRINTFORMX"), None);
        assert_eq!(command_token("XPRINT"), None);
        assert_eq!(command_token("A"), None);
    }
}
