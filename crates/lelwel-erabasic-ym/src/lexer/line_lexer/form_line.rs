use logos::{Lexer, Logos};

use crate::lexer::{Token, TokenSink};

#[derive(Logos, Debug, Clone, Copy, PartialEq, Eq)]
enum FormTok {
    #[token("{")]
    LBrace,
    #[token("%")]
    Percent,
    #[regex(r"\r\n|\r|\n")]
    Newline,
    // escaped characters (excluding newlines)
    #[regex(r"([^\\{%\r\n]|\\[^\r\n])+")]
    Text,
    // isolated `\`
    #[token("\\")]
    TrailingBackslash,
}

// impl From<FormTok> for Token {
//     fn from(item: FormTok) -> Self {
//         match item {
//             FormTok::LBrace => Token::FormLeftBrace,
//             FormTok::Percent => Token::FormPercentOpen,
//             FormTok::Newline => Token::LineTerminator,
//             FormTok::Text => Token::RawString,
//             FormTok::TrailingBackslash => Token::RawString,
//         }
//     }
// }

/// Advances the lexer to the end of the line (including the linebreak) immediately after a FormCommand is pushed.
pub fn lex_form_line<'s>(main: Lexer<'s, Token>, out: &mut TokenSink) -> Lexer<'s, Token> {
    let mut form: Lexer<'s, FormTok> = main.morph();
    skip_leading_ws(&mut form, out);

    loop {
        let Some(res) = form.next() else {
            return form.morph(); // EOF
        };
        let span = form.span();
        match res {
            Ok(FormTok::Text | FormTok::TrailingBackslash) => out.push(Token::RawString, span),
            Ok(FormTok::Newline) => {
                out.push(Token::LineTerminator, span);
                return form.morph();
            }
            Ok(FormTok::LBrace) => {
                out.push(Token::FormLeftBrace, span);
                let (m, hit_eol) =
                    lex_expr(form.morph(), Token::RBrace, Token::FormRightBrace, out);
                if hit_eol {
                    return m;
                }
                form = m.morph();
            }
            Ok(FormTok::Percent) => {
                out.push(Token::FormPercentOpen, span);
                let (m, hit_eol) =
                    lex_expr(form.morph(), Token::Percent, Token::FormPercentClose, out);
                if hit_eol {
                    return m;
                }
                form = m.morph();
            }
            Err(_) => out.push(Token::Error, span),
        }
    }
}

/// Advance the main lexer to the specified token.
/// Return a boolean indicating whether a newline or EOF was encountered before closing.
fn lex_expr<'s>(
    mut lex: Lexer<'s, Token>,
    close: Token,
    close_out: Token,
    out: &mut TokenSink,
) -> (Lexer<'s, Token>, bool) {
    while let Some(res) = lex.next() {
        let span = lex.span();
        let tok = res.unwrap_or(Token::Error);
        if tok == close {
            out.push(close_out, span);
            return (lex, false);
        }
        let eol = tok == Token::LineTerminator;
        out.push(tok, span);
        if eol {
            return (lex, true); // forgot to close
        }
    }
    (lex, true)
}

fn skip_leading_ws(lex: &mut Lexer<FormTok>, out: &mut TokenSink) {
    let n = lex
        .remainder()
        .chars()
        .next()
        .filter(|&c| is_inline_ws(c))
        .map_or(0, char::len_utf8);
    if n > 0 {
        let start = lex.span().end;
        out.push(Token::Whitespace, start..start + n);
        lex.bump(n);
    }
}

// FIXME: Duplicated with the definition in raw_string_line.rs
fn is_inline_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\x0C' | '\u{00A0}')
}
