use super::parser::{Diagnostic, Span};
use codespan_reporting::diagnostic::Label;
use logos::{Lexer, Logos};

#[derive(Debug, Clone, PartialEq, Default)]
pub enum LexerError {
    #[default]
    Invalid,
    UnterminatedString,
    MissingCharacterAfterEscape, // TODO: add more errors if required
}

impl LexerError {
    pub fn into_diagnostic(self, span: Span) -> Diagnostic {
        match self {
            Self::Invalid => Diagnostic::error()
                .with_message("invalid token")
                .with_label(Label::primary((), span)),
            Self::UnterminatedString => Diagnostic::error()
                .with_message("unterminated string")
                .with_label(Label::primary((), span)),
            Self::MissingCharacterAfterEscape => Diagnostic::error()
                .with_message("missing character after escape character")
                .with_label(Label::primary((), span)),
        }
    }
}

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
#[allow(clippy::upper_case_acronyms)]
#[derive(Logos, Debug, PartialEq, Copy, Clone)]
#[logos(error = LexerError)]
pub enum Token {
    EOF,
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
    #[regex("\"", parse_string)]
    StringConst,
    #[token("=")]
    Eq,
    #[token("'=")]
    SQuoteEq,
    #[token("+=")]
    PlusEq,
    #[token("-=")]
    MinusEq,
    #[token("*=")]
    StarEq,
    #[token("/=")]
    SlashEq,
    #[token("%=")]
    PercentEq,
    #[token("<<=")]
    LtLtEq,
    #[token(">>=")]
    GtGtEq,
    #[token("&=")]
    AndEq,
    #[token("|=")]
    PipeEq,
    #[token("^=")]
    HatEq,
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
    #[token("@")]
    At,
    #[regex(r"ARG\:[0-9]+")]
    Argument,
    #[regex(r"ARGS\:[0-9]+")]
    ArgumentString,
    #[token("#DIM")]
    DimInteger,
    #[token("#DIMS")]
    DimString,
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
    #[regex(r"[ \t\f\u00A0]+")]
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
}

// TODO: extend tokenization (e.g. check for mismatched parentheses)
pub fn tokenize(source: &str, diags: &mut Vec<Diagnostic>) -> (Vec<Token>, Vec<Span>) {
    let lexer = Token::lexer(source);
    let mut tokens = vec![];
    let mut spans = vec![];

    for (token, span) in lexer.spanned() {
        match token {
            Ok(token) => {
                tokens.push(token);
            }
            Err(err) => {
                diags.push(err.into_diagnostic(span.clone()));
                tokens.push(Token::Error);
            }
        }
        spans.push(span);
    }

    // lelwel does not allow EOF to be referenced from within the grammar, but
    // this language requires every line (including the last one) to be
    // terminated. If the source does not already end with a LineTerminator,
    // synthesize one right before the implicit EOF so `line_termination` can
    // still match at the end of input.
    if tokens.last() != Some(&Token::LineTerminator) {
        let end = source.len();
        tokens.push(Token::LineTerminator);
        spans.push(end..end);
    }

    (tokens, spans)
}
