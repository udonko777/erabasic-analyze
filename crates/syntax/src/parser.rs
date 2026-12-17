mod error;

use super::lexer::{ErrorSink, LexerError, Token, tokenize};
use crate::model::Severity;

pub use error::ParseError;

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

impl<'a> ParserCallbacks<'a> for Parser<'a> {
    type Diagnostic = SyntaxError;
    type Context = (); // TODO: add context information to the parser if required

    fn create_tokens(
        _context: &mut Self::Context,
        source: &'a str,
        diags: &mut Vec<Self::Diagnostic>,
    ) -> (Vec<Token>, Vec<Span>) {
        let mut lex_errors = ErrorSink::default();
        let tokens = tokenize(source, &mut lex_errors);
        diags.extend(
            lex_errors
                .into_iter()
                .map(|(kind, span)| SyntaxError::Lex { kind, span }),
        );
        tokens
    }

    fn create_diagnostic(&self, span: Span, message: String) -> Self::Diagnostic {
        // Every message of the generated parser is understood (see the tests
        // of `ParseError`), so the fallback is never taken.
        let kind = ParseError::from_message(&message).unwrap_or_else(|| {
            debug_assert!(false, "unknown parser message: {message}");
            ParseError::InvalidSyntax {
                expected: Vec::new(),
            }
        });
        SyntaxError::Parse { kind, span }
    }

    /// Whether the next line is empty: an optional comment, possibly after
    /// `;!;` / `;#;` markers.
    fn predicate_single_line_if_1(&self) -> bool {
        let mut i = 0;
        while matches!(
            self.peek(i),
            Token::NotCommentMarker | Token::DebugCommentMarker
        ) {
            i += 1;
        }
        matches!(self.peek(i), Token::Comment | Token::LineTerminator)
    }

    /// Whether the `,` at the current token is followed by another clause
    /// rather than ending the line (a trailing comma, as in `CASE 1,`).
    fn predicate_case_head_1(&self) -> bool {
        !matches!(self.peek(1), Token::Comment | Token::LineTerminator)
    }
}

/// An error found while lexing or parsing.
///
/// Lexer and parser errors share one type because the generated parser
/// collects both into the same list.
#[derive(Debug, Clone, PartialEq)]
pub enum SyntaxError {
    Lex { kind: LexerError, span: Span },
    Parse { kind: ParseError, span: Span },
}

impl SyntaxError {
    pub fn span(&self) -> &Span {
        match self {
            Self::Lex { span, .. } | Self::Parse { span, .. } => span,
        }
    }

    pub fn severity(&self) -> Severity {
        match self {
            Self::Lex { kind, .. } => kind.severity(),
            Self::Parse { kind, .. } => kind.severity(),
        }
    }
}
