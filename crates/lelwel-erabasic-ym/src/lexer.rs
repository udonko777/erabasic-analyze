mod continuation;
mod error;
mod form;
mod line_lexer;
mod whitespace;

use std::ops::Range;

use crate::model::Span;
use crate::model::diagnostic::Diagnostic;
use continuation::{LexerExtras, line_break_token, logical_line_len};
use error::LexerError;
use logos::{Lexer, Logos};

use line_lexer::assignment_line::{AssignHead, push_assign_rhs_tail};
use line_lexer::macro_line::push_label_tail;
use line_lexer::raw_string_line::push_raw_string_tail;

// A line break ends the string as unterminated, since erabasic string
// literals never span logical lines. Inside a continuation block the inner
// line breaks are part of the logical line (joined with a space in Emuera), so
// the string may continue on the next physical line.
fn parse_string(lexer: &mut Lexer<'_, Token>) -> Result<(), LexerError> {
    let literal_sign = lexer.slice().chars().next().unwrap();
    let rest = lexer.remainder();
    let body = &rest[..logical_line_len(lexer)];
    let mut text = body.char_indices();
    while let Some((i, c)) = text.next() {
        match c {
            '\\' => {
                if text.next().is_none() {
                    lexer.bump(i + 1);
                    return Err(if body.len() == rest.len() {
                        LexerError::MissingCharacterAfterEscape
                    } else {
                        LexerError::UnterminatedString
                    });
                }
            }
            _ if c == literal_sign => {
                lexer.bump(i + 1);
                return Ok(());
            }
            _ => {}
        }
    }
    lexer.bump(body.len());
    Err(LexerError::UnterminatedString)
}

// Inside a continuation block, a comment swallows the rest of the logical
// line, i.e. every following inner line, as in Emuera.
fn lex_comment(lexer: &mut Lexer<'_, Token>) -> Result<(), LexerError> {
    lexer.bump(logical_line_len(lexer));
    Ok(())
}

// TODO: implement lexer
#[derive(Logos, Debug, PartialEq, Copy, Clone)]
#[logos(error = LexerError, extras = LexerExtras)]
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
    /// A line consisting solely of `{`, opening a line continuation block.
    /// See [`continuation`].
    ContinuationOpen,
    /// A line break inside a line continuation block.
    ContinuationBreak,
    /// A line consisting solely of `}`, closing a line continuation block.
    ContinuationClose,
    #[regex(";", lex_comment)]
    Comment,
    Error,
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
    // whether the lexer is at the start of a physical line
    let mut line_start = true;
    loop {
        // a raw string, comment, etc. may have consumed up to the closing
        // line of a continuation block without leaving a line break behind
        if line_start || lexer.extras.block_end == Some(lexer.span().end) {
            line_start = false;
            if lexer.extras.block_end.is_none() {
                continuation::line_start(&mut lexer, &mut out, diags);
            } else {
                continuation::inner_line_start(&mut lexer, &mut out);
            }
        }
        let Some(result) = lexer.next() else {
            break;
        };
        let span = lexer.span();

        let prev_head = head;
        let token = match result {
            Ok(Token::LineTerminator) => {
                line_start = true;
                line_break_token(&lexer, span.end)
            }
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
                let line_len = logical_line_len(&lexer);
                push_assign_rhs_tail(&mut out, &rest[..line_len], start);
                lexer.bump(line_len);
            }
            Token::RawStringCommand => {
                let start = span.end;
                out.push(token, span);

                let rest = lexer.remainder();
                let line_len = logical_line_len(&lexer);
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

                let line = &rest[..logical_line_len(&lexer)];
                let code_len = line.find(';').unwrap_or(line.len());
                push_label_tail(&mut out, &line[name_len..code_len], start + name_len);
                lexer.bump(code_len);
            }
            Token::FormCommand => {
                out.push(token, span);
                // a single leading whitespace (or a line break inside a
                // continuation block) is a separator, not part of the text
                let ws_len = continuation::separator_len(lexer.remainder());
                let start = lexer.span().end;
                continuation::push_trivia(&mut out, &lexer.remainder()[..ws_len], start);
                lexer.bump(ws_len);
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
