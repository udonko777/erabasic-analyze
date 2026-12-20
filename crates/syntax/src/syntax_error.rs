use crate::lexer::LexerError;
use crate::model::Severity;
use crate::parser::{ParseError, Span};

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
