use logos::{Lexer, Logos};

use crate::lexer::{Token, TokenSink};

#[derive(Logos, Debug, Clone, Copy, PartialEq, Eq)]
enum FormToken {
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
    #[regex(r"\*\*\*|\/\/\/|\$\$\$|\+\+\+|\=\=\=")]
    TripleSigil,
}

// impl From<FormToken> for Token {
//     fn from(item: FormToken) -> Self {
//         match item {
//             FormToken::LBrace => Token::FormLeftBrace,
//             FormToken::Percent => Token::FormPercentOpen,
//             FormToken::Newline => Token::LineTerminator,
//             FormToken::Text => Token::RawString,
//             FormToken::TrailingBackslash => Token::RawString,
//         }
//     }
// }

/// Advances the lexer to the end of the line (including the linebreak) immediately after a FormCommand is pushed.
pub fn lex_form_line<'s>(main: Lexer<'s, Token>, out: &mut TokenSink) -> Lexer<'s, Token> {
    let mut form: Lexer<'s, FormToken> = main.morph();
    skip_leading_ws(&mut form, out);

    loop {
        let Some(res) = form.next() else {
            return form.morph(); // EOF
        };
        let span = form.span();
        match res {
            Ok(FormToken::Text | FormToken::TrailingBackslash) => out.push(Token::RawString, span),
            Ok(FormToken::TripleSigil) => out.push(Token::FormTripleSigil, span),
            Ok(FormToken::Newline) => {
                out.push(Token::LineTerminator, span);
                return form.morph();
            }
            Ok(FormToken::LBrace) => {
                out.push(Token::FormLeftBrace, span);
                let (m, hit_eol) =
                    lex_expr(form.morph(), Token::RBrace, Token::FormRightBrace, out);
                if hit_eol {
                    return m;
                }
                form = m.morph();
            }
            Ok(FormToken::Percent) => {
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

fn skip_leading_ws(lex: &mut Lexer<FormToken>, out: &mut TokenSink) {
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
