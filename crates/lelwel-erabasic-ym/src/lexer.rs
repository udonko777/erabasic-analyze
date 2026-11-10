mod error;
mod form;
mod line_lexer;
mod whitespace;

use std::ops::Range;

use crate::model::Span;
use crate::model::diagnostic::Diagnostic;
use error::LexerError;
use logos::{Lexer, Logos};

use line_lexer::assignment_line::{AssignHead, push_assign_rhs_tail};
use line_lexer::macro_line::push_label_tail;
use line_lexer::raw_string_line::push_raw_string_tail;

// unescaped line break always ends the string as unterminated,
// since erabasic string literals never span physical lines.
fn parse_string(lexer: &mut Lexer<'_, Token>) -> Result<(), LexerError> {
    let literal_sign = lexer.slice().chars().next().unwrap();
    let mut text = lexer.remainder().chars();
    while let Some(c) = text.next() {
        match c {
            '\\' => {
                lexer.bump(1);
                match text.next() {
                    None => return Err(LexerError::MissingCharacterAfterEscape),
                    Some('\n' | '\r') => {
                        return Err(LexerError::UnterminatedString);
                    }
                    Some(escaped) => lexer.bump(escaped.len_utf8()),
                }
            }
            _ if c == literal_sign => {
                lexer.bump(1);
                return Ok(());
            }
            _ if matches!(c, '\n' | '\r') => {
                return Err(LexerError::UnterminatedString);
            }
            _ => lexer.bump(c.len_utf8()),
        }
    }
    Err(LexerError::UnterminatedString)
}

fn lex_comment(lexer: &mut Lexer<'_, Token>) -> Result<(), LexerError> {
    let rest = lexer.remainder();
    for c in rest.chars() {
        if matches!(c, '\n' | '\r') {
            break;
        }
        lexer.bump(c.len_utf8());
    }
    Ok(())
}

// TODO: implement lexer
#[derive(Logos, Debug, PartialEq, Copy, Clone)]
#[logos(error = LexerError)]
pub enum Token {
    EOF,
    #[regex( r"(PRINTSINGLE[KD]?|PRINTPLAIN|PRINTL?C[KD]?|PRINT[KD]?[LW]?|DATA|CUSTOMDRAWLINE|SETCOLORBYNAME|SETBGCOLORBYNAME|STRLENU?|ESCAPE|DEBUGPRINTL?)")]
    RawStringCommand,
    RawString,
    LabelTrailing,
    /// Right-hand side of an `=` / `==` assignment, tokenized later once the
    /// destination type is known. See `AssignHead`.
    AssignRhs,
    #[token(";!;")]
    NotCommentMarker,
    #[token(";#;")]
    DebugCommentMarker,
    // A sequence of characters that excludes whitespace and ASCII punctuation/symbols
    // (i.e. only letters, underscores, backticks, or non-ASCII characters are allowed)
    // and does not begin with a digit.
    #[regex(r"(?x)
        [^\s               # no whitespace
         !-/ :-@ \[-^ {-~  # no ASCII punctuation/symbols (covers every printable ASCII char except letters, digits, underscore, backtick)
         0-9]              # can't start with a digit
        [^\s !-/ :-@ \[-^ {-~]*
    ")]
    Identifier,
    #[regex(r"[0-9]+")]
    DecimalConst,
    #[regex(r"0(x|X)[0-9a-fA-F]+")]
    HexConst,
    #[regex(r"0(b|B)[01]+")]
    BinaryConst,
    #[regex(r"[0-9]+(p|P)[0-9]+")]
    ScaledPowerOfTwoConst,
    #[regex(r"[0-9]+(e|E)[0-9]+")]
    ExponentIntegerConst,
    #[token("\"", parse_string)]
    StringConst,
    /// `@"`; the body is lexed by `form::lex_form_string`.
    #[token("@\"")]
    FormStringOpen,
    FormStringClose,
    /// `\@`; the rest is lexed by `form::lex_yen_at`.
    #[token("\\@")]
    YenAtOpen,
    YenAtQuest,
    YenAtSharp,
    YenAtClose,
    #[token("=")]
    Eq,
    #[regex(r"(\+|-|\*|/|%|<<|>>|&|\||\^)=")]
    CompoundAssign,
    #[token("'=")]
    SQuoteEq,
    #[token(",")]
    Comma,
    #[token("++")]
    PlusPlus,
    #[token("--")]
    MinusMinus,
    #[token("!")]
    Excl,
    #[token("~")]
    Tilde,
    #[token("*")]
    Star,
    #[token("/")]
    Slash,
    #[token("%")]
    Percent,
    #[token("+")]
    Plus,
    #[token("-")]
    Minus,
    #[token("<<")]
    LtLt,
    #[token(">>")]
    GtGt,
    #[token("<")]
    Lt,
    #[token(">")]
    Gt,
    #[token("<=")]
    Leq,
    #[token(">=")]
    Geq,
    #[token("==")]
    EqEq,
    #[token("!=")]
    Neq,
    #[token("&")]
    And,
    #[token("|")]
    Pipe,
    #[token("^")]
    Hat,
    #[token("&&")]
    AndAnd,
    #[token("||")]
    PipePipe,
    #[token("^^")]
    HatHat,
    #[token("!&")]
    ExclAnd,
    #[token("!|")]
    ExclPipe,
    #[token("?")]
    Quest,
    #[token("#")]
    Hash,
    #[token("(")]
    LPar,
    #[token(")")]
    RPar,
    #[token("{")]
    LBrace,
    #[token("}")]
    RBrace,
    #[token(":")]
    Colon,
    #[token("$")]
    Dollar,
    #[token("@")]
    At,
    #[regex(r"ARG\:[0-9]+")]
    Argument,
    #[regex(r"ARGS\:[0-9]+")]
    ArgumentString,
    #[regex("#DIMS?")]
    HashDIM,
    #[token("#SINGLE")]
    HashSINGLE,
    #[token("#PRI")]
    HashPRI,
    #[token("#LATER")]
    HashLATER,
    #[token("#ONLY")]
    HashONLY,
    #[token("#FUNCTION")]
    HashFUNCTION,
    #[token("#FUNCTIONS")]
    HashFUNCTIONS,
    #[token("#LOCALSIZE")]
    HashLOCALSIZE,
    #[token("#LOCALSSIZE")]
    HashLOCALSSIZE,
    #[token("#DEFINE")]
    HashDEFINE,
    #[token("SAVEDATA")]
    SaveDataSpecifier,
    #[token("CHARADATA")]
    CharaDataSpecifier,
    #[token("GLOBAL")]
    GlobalSpecifier,
    #[token("DYNAMIC")]
    DynamicSpecifier,
    #[token("STATIC")]
    StaticSpecifier,
    #[token("CONST")]
    ConstSpecifier,
    #[token("REF")]
    RefSpecifier,
    #[token("[SKIPSTART]")]
    MetaSkipStart,
    #[token("[SKIPEND]")]
    MetaSkipEnd,
    #[token("[IF")]
    MetaIfDef,
    #[token("[IF_DEBUG]")]
    MetaIfDebug,
    #[token("[IF_NDEBUG]")]
    MetaIfNotDebug,
    #[token("[ELSEIF")]
    MetaElseIf,
    #[token("[ELSE]")]
    MetaElse,
    #[token("[ENDIF]")]
    MetaEndIf,
    #[token("]")]
    RBrak,
    #[token("SIF")]
    SIf,
    #[token("IF")]
    If,
    #[token("ELSEIF")]
    ElseIf,
    #[token("ELSE")]
    Else,
    #[token("ENDIF")]
    EndIf,
    #[token("SELECTCASE")]
    SelectCase,
    #[token("CASE")]
    Case,
    #[token("CASEELSE")]
    CaseElse,
    #[token("ENDSELECT")]
    EndSelect,
    #[token("IS")]
    Is,
    #[token("TO")]
    To,
    #[token("REPEAT")]
    Repeat,
    #[token("REND")]
    Rend,
    #[token("FOR")]
    For,
    #[token("NEXT")]
    Next,
    #[token("WHILE")]
    While,
    #[token("WEND")]
    Wend,
    #[token("DO")]
    Do,
    #[token("LOOP")]
    Loop,
    // issue#3
    #[regex(r"[ \t\f\u00A0\u3000]+")]
    Whitespace,
    #[token("RETURN", ignore(case))]
    Return,
    #[token("RETURNF", ignore(case))]
    ReturnF,
    #[token("RETURNFORM", ignore(case))]
    ReturnForm,
    #[regex(r"\r?\n")]
    LineTerminator,
    #[regex(";", lex_comment)]
    Comment,
    Error,
    // FIXME: add more!!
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
        THROW
        DEBUGPRINTFORM|
        DEBUGPRINTFORML|
        PUTFORM
    "
    )]
    FormCommand,
    FormLeftBrace,
    FormRightBrace,
    FormPercentOpen,
    FormPercentClose,
    FormTripleSigil,
}

#[derive(Default, Debug)]
struct TokenSink {
    tokens: Vec<Token>,
    spans: Vec<Range<usize>>,
}

impl TokenSink {
    fn push(&mut self, token: Token, span: Range<usize>) {
        self.tokens.push(token);
        self.spans.push(span);
    }
}

fn is_ident_start(c: char) -> bool {
    !c.is_whitespace() && (!c.is_ascii_punctuation() || c == '_' || c == '`') && !c.is_ascii_digit()
}

fn is_ident_continue(c: char) -> bool {
    !c.is_whitespace() && (!c.is_ascii_punctuation() || c == '_' || c == '`')
}

fn ident_len(s: &str) -> usize {
    let mut chars = s.char_indices();

    let Some((_, first)) = chars.next() else {
        return 0;
    };

    if !is_ident_start(first) {
        return 0;
    }

    chars
        .find(|&(_, c)| !is_ident_continue(c))
        .map_or(s.len(), |(i, _)| i)
}

// TODO: extend tokenization (e.g. check for mismatched parentheses)
pub fn tokenize(source: &str, diags: &mut Vec<Diagnostic<()>>) -> (Vec<Token>, Vec<Span>) {
    let mut lexer = Token::lexer(source);
    let mut out = TokenSink::default();
    let mut head = AssignHead::LineStart;
    while let Some(result) = lexer.next() {
        let span = lexer.span();

        let prev_head = head;
        let token = match result {
            Ok(token) => token,
            Err(err) => {
                head = AssignHead::NotAssign;
                diags.push(err.into_diagnostic(span.clone()));
                out.push(Token::Error, span);
                continue;
            }
        };
        head = head.next(&token);

        match token {
            token @ (Token::Eq | Token::EqEq) if prev_head == AssignHead::AfterTerm => {
                let start = span.end;
                out.push(token, span);

                let rest = lexer.remainder();
                let line_len = rest.find(['\r', '\n']).unwrap_or(rest.len());
                push_assign_rhs_tail(&mut out, &rest[..line_len], start);
                lexer.bump(line_len);
            }
            Token::RawStringCommand => {
                let start = span.end;
                out.push(token, span);

                let rest = lexer.remainder();
                let line_len = rest.find(['\r', '\n']).unwrap_or(rest.len());
                push_raw_string_tail(&mut out, &rest[..line_len], start);
                lexer.bump(line_len);
            }
            Token::Dollar => {
                let start = span.end;
                out.push(token, span);

                let rest = lexer.remainder();
                let name_len = ident_len(rest); // same as Token::Identifier regex
                if name_len > 0 {
                    out.push(Token::Identifier, start..start + name_len);
                }

                let line_len = rest.find(['\r', '\n']).unwrap_or(rest.len());
                let line = &rest[..line_len];
                let code_len = line.find(';').unwrap_or(line.len());
                push_label_tail(&mut out, &line[name_len..code_len], start + name_len);
                lexer.bump(code_len);
            }
            Token::FormCommand => {
                out.push(token, span);
                // a single leading whitespace is a separator, not part of the text
                let ws_len = lexer
                    .remainder()
                    .chars()
                    .next()
                    .filter(|&c| whitespace::is_inline_ws(c))
                    .map_or(0, char::len_utf8);
                if ws_len > 0 {
                    let start = lexer.span().end;
                    out.push(Token::Whitespace, start..start + ws_len);
                    lexer.bump(ws_len);
                }
                form::lex_form_line(&mut lexer, &mut out, diags);
            }
            Token::FormStringOpen => {
                out.push(token, span);
                form::lex_form_string(&mut lexer, &mut out, diags);
            }
            Token::YenAtOpen => {
                out.push(token, span);
                form::lex_yen_at(&mut lexer, &mut out, diags);
            }
            token => {
                out.push(token, span);
            }
        }
    }

    // lelwel does not allow EOF to be referenced from within the grammar, but
    // this language requires every line (including the last one) to be
    // terminated. If the source does not already end with a LineTerminator,
    // synthesize one right before the implicit EOF so `line_termination` can
    // still match at the end of input.
    if out.tokens.last() != Some(&Token::LineTerminator) {
        let end = source.len();
        out.push(Token::LineTerminator, end..end);
    }

    (out.tokens, out.spans)
}
