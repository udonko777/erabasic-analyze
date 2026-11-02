use crate::model::Span;
use crate::model::diagnostic::Diagnostic;

use crate::lexer::TokenSink;

use crate::lexer::error::LexerError;
use logos::{Lexer, Logos};

#[derive(Logos, Debug, PartialEq, Copy, Clone)]
#[logos(error = LexerError)]
pub enum FormToken {

}

pub fn tokenize(source: &str, diags: &mut Vec<Diagnostic<()>>) -> (Vec<FormToken>, Vec<Span>) {
    let mut lexer = FormToken::lexer(source);
    let mut out = TokenSink::default();

    todo!("まだ使ってない");
}
