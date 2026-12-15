use super::lexer::{Token, tokenize};

// TODO: change if codespan_reporting is not used
use crate::model::diagnostic::{Diagnostic, Label};

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

impl<'a> ParserCallbacks<'a> for Parser<'a> {
    type Diagnostic = Diagnostic<()>;
    type Context = (); // TODO: add context information to the parser if required

    fn create_tokens(
        _context: &mut Self::Context,
        source: &'a str,
        diags: &mut Vec<Self::Diagnostic>,
    ) -> (Vec<Token>, Vec<Span>) {
        tokenize(source, diags)
    }
    fn create_diagnostic(&self, span: Span, message: String) -> Self::Diagnostic {
        Self::Diagnostic::error()
            .with_message(message)
            .with_label(Label::primary((), span))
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
