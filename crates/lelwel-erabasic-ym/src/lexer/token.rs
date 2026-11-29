//! The [`Token`] type and the logos callbacks of the main lexer.

use logos::{Lexer, Logos};

use crate::lexer::error::LexerError;

/// State of the logical line being lexed, shared with the logos callbacks.
#[derive(Debug, Default, Clone, Copy)]
pub struct LineExtras {
    /// Whether the line ends at the end of input, without a line break.
    pub(super) at_end_of_input: bool,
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

// `[[` only starts a rename reference if `]]` closes it later in the logical
// line. Otherwise the `[[` itself is the error, and the rest of the line is
// lexed as usual.
fn check_rename_ref(lexer: &mut Lexer<'_, Token>) -> Result<(), LexerError> {
    if lexer.remainder().contains("]]") {
        Ok(())
    } else {
        Err(LexerError::UnterminatedRenameRef)
    }
}

// TODO: implement lexer
#[derive(Logos, Debug, PartialEq, Copy, Clone)]
#[logos(error = LexerError, extras = LineExtras)]
pub enum Token {
    EOF,
    /// A command whose argument is raw text (`PRINT` and friends); its
    /// argument is lexed by `line::raw_string_line::lex_raw_string`.
    /// Recognized only at the start of a statement (`line::command`).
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
    /// A decimal literal, optionally with a fractional part (`1.5`, `1.`,
    /// `.5`). A literal with a fractional part may also take an exponent
    /// (`1.5e3`, `1.5e-3`, `1.5e+3`).
    /// Emuera only accepts a fractional part as the second argument of
    /// `TIMES`; that restriction is left to semantic analysis.
    #[regex(
        r"(?x)
        [0-9]+|
         ([0-9]+ \. [0-9]* | \. [0-9]+) ([eE] [+-]? [0-9]+)?
    "
    )]
    DecimalConst,
    #[regex(r"0(x|X)[0-9a-fA-F]+")]
    HexConst,
    #[regex(r"0(b|B)[01]+")]
    BinaryConst,
    /// An integer scaled by a power of two (`1p5`). The exponent may be
    /// signed (`1p-3`, `1p+3`), as Emuera's `LexicalAnalyzer.ReadInt64`
    /// reads it; the value is truncated to an integer.
    #[regex(r"[0-9]+(p|P)[+-]?[0-9]+")]
    ScaledPowerOfTwoConst,
    /// An integer with a decimal exponent (`13e3`). The exponent may be
    /// signed (`1e-3`, `1e+3`), as Emuera's `LexicalAnalyzer.ReadInt64`
    /// reads it; the value is truncated to an integer.
    #[regex(r"[0-9]+(e|E)[+-]?[0-9]+")]
    ExponentIntegerConst,
    #[token("\"", parse_string)]
    StringConst,
    /// `@"`; the body is lexed by `line::form::lex_form_string`.
    #[token("@\"")]
    FormStringOpen,
    FormStringClose,
    /// `\@`; the rest is lexed by `line::form::lex_yen_at`.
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
    /// The storage specifiers of `#DIM` (`SAVEDATA`, `GLOBAL`, ...).
    /// Recognized only right after `#DIM` (`line::dim_line`); elsewhere their
    /// names are plain identifiers, e.g. the variable `GLOBAL`.
    SaveDataSpecifier,
    CharaDataSpecifier,
    GlobalSpecifier,
    DynamicSpecifier,
    StaticSpecifier,
    ConstSpecifier,
    RefSpecifier,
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
    /// The line break ending a logical line. Pushed by [`tokenize`](super::tokenize).
    LineTerminator,
    /// A line consisting solely of `{`, opening a line continuation block.
    /// See [`logical_line`](super::logical_line).
    ContinuationOpen,
    /// A line break inside a line continuation block. Since the lexer only
    /// sees one logical line, every line break it finds is one of these.
    #[regex(r"\r?\n")]
    ContinuationBreak,
    /// A line consisting solely of `}`, closing a line continuation block.
    ContinuationClose,
    #[regex(";", lex_comment)]
    Comment,
    /// A `[SKIPSTART]` / `[SKIPEND]` region, from the `[` of `[SKIPSTART]` to
    /// the end of the `[SKIPEND]` line. Pushed by [`tokenize`](super::tokenize);
    /// see `logical_line::skip`.
    SkipRegion,
    /// An `[IF]` / `[IF_DEBUG]` / `[IF_NDEBUG]` / `[ELSEIF]` / `[ELSE]` /
    /// `[ENDIF]` directive, from its `[` to the end of the line. Pushed by
    /// [`tokenize`](super::tokenize); see `logical_line::conditional`.
    ConditionalDirective,
    Error,
    #[token("[[", check_rename_ref)]
    LBrak2,
    RBrak2,
    /// A PRINTV-family command; its arguments are lexed by
    /// `line::print_v_line::lex_print_v`.
    /// Recognized only at the start of a statement (`line::command`).
    SQuoteLiteralCommand,
    /// `'…` in PRINTV arguments, up to the next `,` or the end of the line.
    SQuoteLiteral,
    /// A FORM command (`PRINTFORM` and friends); its argument is FORM text,
    /// lexed by `line::form::lex_form_line`.
    /// Recognized only at the start of a statement (`line::command`).
    FormCommand,
    /// A CALLFORM-family command (`CALLFORM`, `JUMPFORM`, `GOTOFORM` and
    /// their `TRY` variants). The function name is FORM text up to `(`, `[`,
    /// `,` or `;` (lexed by `line::form::lex_call_form_name`); the arguments
    /// after it are ordinary expressions.
    /// Recognized only at the start of a statement (`line::command`).
    CallFormCommand,
    /// A GOTO-family command (`GOTO`, `TRYGOTO`, `TRYCGOTO`). The word right
    /// after it is the label name, lexed as an [`Token::Identifier`] even if
    /// it is a keyword (`line::goto_line`).
    /// Recognized only at the start of a statement (`line::command`).
    GotoCommand,
    FormLeftBrace,
    FormRightBrace,
    FormPercentOpen,
    FormPercentClose,
    FormTripleSigil,
}
