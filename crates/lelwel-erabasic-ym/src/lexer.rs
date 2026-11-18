mod error;
mod form;
mod line_lexer;
mod logical_line;
mod whitespace;

use std::ops::Range;

use crate::model::Span;
use crate::model::diagnostic::Diagnostic;
use error::LexerError;
use logos::{Lexer, Logos};

use line_lexer::assignment_line::{AssignHead, push_assign_rhs_tail};
use line_lexer::macro_line::push_label_tail;
use line_lexer::raw_string_line::push_raw_string_tail;
use line_lexer::rename_ref::push_rename_ref_tail;

/// State of the logical line being lexed, shared with the logos callbacks.
#[derive(Debug, Default, Clone, Copy)]
pub struct LineExtras {
    /// Whether the line ends at the end of input, without a line break.
    pub at_end_of_input: bool,
}

// The lexer only sees one logical line, so a string never spans logical
// lines. Inside a continuation block the inner line breaks are part of the
// logical line (joined with a space in Emuera), so the string may continue on
// the next physical line.
fn parse_string(lexer: &mut Lexer<'_, Token>) -> Result<(), LexerError> {
    let literal_sign = lexer.slice().chars().next().unwrap();
    let rest = lexer.remainder();
    let mut text = rest.char_indices();
    while let Some((i, c)) = text.next() {
        match c {
            '\\' => {
                if text.next().is_none() {
                    lexer.bump(i + 1);
                    return Err(if lexer.extras.at_end_of_input {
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
    lexer.bump(rest.len());
    Err(LexerError::UnterminatedString)
}

// Inside a continuation block, a comment swallows the rest of the logical
// line, i.e. every following inner line, as in Emuera.
fn lex_comment(lexer: &mut Lexer<'_, Token>) -> Result<(), LexerError> {
    lexer.bump(lexer.remainder().len());
    Ok(())
}

// TODO: implement lexer
#[derive(Logos, Debug, PartialEq, Copy, Clone)]
#[logos(error = LexerError, extras = LineExtras)]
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
    #[token("RETURN")]
    Return,
    #[token("RETURNF")]
    ReturnF,
    #[token("RETURNFORM")]
    ReturnForm,
    /// The line break ending a logical line. Pushed by [`tokenize`].
    LineTerminator,
    /// A line consisting solely of `{`, opening a line continuation block.
    /// See [`logical_line`].
    ContinuationOpen,
    /// A line break inside a line continuation block. Since the lexer only
    /// sees one logical line, every line break it finds is one of these.
    #[regex(r"\r?\n")]
    ContinuationBreak,
    /// A line consisting solely of `}`, closing a line continuation block.
    ContinuationClose,
    #[regex(";", lex_comment)]
    Comment,
    Error,
    #[token("[[")]
    LBrak2,
    RBrak2,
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
    let mut out = TokenSink::default();
    for line in logical_line::split(source, diags) {
        if let Some(open) = &line.open {
            open.push_to(&mut out, source);
        }
        let extras = LineExtras {
            at_end_of_input: line.close.is_none() && line.terminator.is_none(),
        };
        lex_line(source, line.body, extras, &mut out, diags);
        if let Some(close) = &line.close {
            close.push_to(&mut out, source);
        }
        if let Some(terminator) = line.terminator {
            out.push(Token::LineTerminator, terminator);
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

/// Lexes the body of one logical line.
///
/// The lexer input is cut off at the end of the body, so everything that
/// scans "to the end of the line" just takes the rest of the input. Spans
/// stay offsets into `source`, since the input starts at the start of
/// `source`.
fn lex_line(
    source: &str,
    body: Range<usize>,
    extras: LineExtras,
    out: &mut TokenSink,
    diags: &mut Vec<Diagnostic<()>>,
) {
    let mut lexer = Token::lexer_with_extras(&source[..body.end], extras);
    lexer.bump(body.start);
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

        let end = span.end;
        out.push(token, span);
        match token {
            Token::Eq | Token::EqEq if prev_head == AssignHead::AfterTerm => {
                push_assign_rhs_tail(out, lexer.remainder(), end);
                lexer.bump(lexer.remainder().len());
            }
            Token::RawStringCommand => {
                push_raw_string_tail(out, lexer.remainder(), end);
                lexer.bump(lexer.remainder().len());
            }
            Token::LBrak2 => match push_rename_ref_tail(out, lexer.remainder(), end) {
                Some(len) => lexer.bump(len),
                None => {
                    // only `[[` is an error; the rest is lexed as usual
                    let lbrak2 = out.spans.last().unwrap().clone();
                    *out.tokens.last_mut().unwrap() = Token::Error;
                    diags.push(LexerError::UnterminatedRenameRef.into_diagnostic(lbrak2));
                }
            },
            Token::Dollar => {
                let rest = lexer.remainder();
                let name_len = ident_len(rest); // same as Token::Identifier regex
                if name_len > 0 {
                    out.push(Token::Identifier, end..end + name_len);
                }

                let code_len = rest.find(';').unwrap_or(rest.len());
                push_label_tail(out, &rest[name_len..code_len], end + name_len);
                lexer.bump(code_len);
            }
            Token::FormCommand => {
                // a single leading whitespace (or a line break inside a
                // continuation block) is a separator, not part of the text
                let ws_len = whitespace::separator_len(lexer.remainder());
                whitespace::push_trivia(out, &lexer.remainder()[..ws_len], end);
                lexer.bump(ws_len);
                form::lex_form_line(&mut lexer, out, diags);
            }
            Token::FormStringOpen => {
                form::lex_form_string(&mut lexer, out, diags);
            }
            Token::YenAtOpen => {
                form::lex_yen_at(&mut lexer, out, diags);
            }
            _ => {}
        }
    }
}
