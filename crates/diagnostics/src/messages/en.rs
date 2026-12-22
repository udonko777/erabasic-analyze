//! English messages, the fallback for other languages.

use semantics::SemanticErrorKind;
use syntax::lexer::LexerError;
use syntax::parser::Found;

use super::Messages;

pub(super) struct En;

impl Messages for En {
    fn lexer(err: &LexerError) -> &'static str {
        match err {
            LexerError::Invalid => "invalid token",
            LexerError::UnterminatedString => "unterminated string",
            LexerError::MissingCharacterAfterEscape => "missing character after escape character",
            LexerError::UnterminatedFormString => {
                "unterminated formatted string: missing closing `\"`"
            }
            LexerError::UnterminatedFormPercent => "missing closing `%`",
            LexerError::UnterminatedFormBrace => "missing closing `}`",
            LexerError::MissingYenAtQuestion => "missing `?` after `\\@` condition",
            LexerError::UnterminatedYenAt => "missing closing `\\@`",
            LexerError::MissingYenAtHash => {
                "missing `#` in `\\@`; the false branch is treated as an empty string"
            }
            LexerError::UnexpectedContinuationEnd => "unexpected `}` outside a line continuation",
            LexerError::CharacterAfterContinuation => {
                "the opening line of a line continuation must contain only `{`"
            }
            LexerError::UnexpectedContinuation => "line continuations cannot be nested",
            LexerError::CharacterAfterContinuationEnd => {
                "the closing line of a line continuation must contain only `}`"
            }
            LexerError::NotCloseLineContinuation => {
                "unterminated line continuation: missing closing `}` line"
            }
            LexerError::UnterminatedRenameRef => "missing closing `]]`",
            LexerError::CharacterAfterSkipDirective => {
                "characters after a `[SKIPSTART]` / `[SKIPEND]` directive are ignored"
            }
            LexerError::UnterminatedSkip => {
                "unterminated `[SKIPSTART]`: missing `[SKIPEND]`; the rest of the file is skipped"
            }
            LexerError::UnexpectedSkipEnd => {
                "`[SKIPEND]` without a matching `[SKIPSTART]` is ignored"
            }
            LexerError::CharacterAfterConditionalDirective => {
                "characters after a conditional directive are ignored"
            }
            LexerError::UnterminatedConditionalDirective => {
                "missing closing `]` of a conditional directive"
            }
        }
    }

    /// The message exactly as lelwel words it.
    fn invalid_syntax(expected: &[&str]) -> String {
        match expected {
            [] => "invalid syntax".to_owned(),
            [one] => format!("invalid syntax, expected: {one}"),
            _ => format!("invalid syntax, expected one of: {}", expected.join(", ")),
        }
    }

    fn token_name(_: &str) -> Option<&'static str> {
        None
    }

    fn unclosed_block(open: &str, close: &str) -> String {
        format!("`{open}` is not closed: missing `{close}`")
    }

    fn unclosed_block_found(found: Found, close: &str, found_close: &str) -> String {
        match found {
            Found::EndOfFile => format!("the file ends here without `{close}`"),
            Found::Function => format!("the function ends here without `{close}`"),
            Found::Close(_) => format!("`{found_close}` found here instead of `{close}`"),
            Found::Other => format!("`{close}` expected here"),
        }
    }

    fn semantic(err: &SemanticErrorKind) -> &'static str {
        match err {
            SemanticErrorKind::BreakOutsideLoop => "`BREAK` outside a loop",
            SemanticErrorKind::ContinueOutsideLoop => "`CONTINUE` outside a loop",
            SemanticErrorKind::ReturnInMethod => {
                "`RETURN` cannot be used in a `#FUNCTION` / `#FUNCTIONS` function"
            }
            SemanticErrorKind::ReturnFOutsideMethod => {
                "`RETURNF` can only be used in a `#FUNCTION` / `#FUNCTIONS` function"
            }
        }
    }
}
