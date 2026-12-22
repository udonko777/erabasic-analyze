//! Japanese messages.

use semantics::SemanticErrorKind;
use syntax::lexer::LexerError;
use syntax::parser::Found;

use super::Messages;

pub(super) struct Ja;

impl Messages for Ja {
    fn lexer(err: &LexerError) -> &'static str {
        match err {
            LexerError::Invalid => "不正なトークンです",
            LexerError::UnterminatedString => "文字列が閉じられていません",
            LexerError::MissingCharacterAfterEscape => "エスケープ文字の後に文字がありません",
            LexerError::UnterminatedFormString => {
                "書式付き文字列が閉じられていません: 閉じる `\"` がありません"
            }
            LexerError::UnterminatedFormPercent => "閉じる `%` がありません",
            LexerError::UnterminatedFormBrace => "閉じる `}` がありません",
            LexerError::MissingYenAtQuestion => "`\\@` の条件の後に `?` がありません",
            LexerError::UnterminatedYenAt => "閉じる `\\@` がありません",
            LexerError::MissingYenAtHash => {
                "`\\@` に `#` がありません。条件が偽のときは空文字列として扱われます"
            }
            LexerError::UnexpectedContinuationEnd => "行連結の外に `}` があります",
            LexerError::CharacterAfterContinuation => "行連結の開始行には `{` だけを書いてください",
            LexerError::UnexpectedContinuation => "行連結は入れ子にできません",
            LexerError::CharacterAfterContinuationEnd => {
                "行連結の終了行には `}` だけを書いてください"
            }
            LexerError::NotCloseLineContinuation => {
                "行連結が閉じられていません: 終了行 `}` がありません"
            }
            LexerError::UnterminatedRenameRef => "閉じる `]]` がありません",
            LexerError::CharacterAfterSkipDirective => {
                "`[SKIPSTART]` / `[SKIPEND]` の後ろの文字は無視されます"
            }
            LexerError::UnterminatedSkip => {
                "`[SKIPSTART]` が閉じられていません: `[SKIPEND]` がないため、ファイルの残りはすべてスキップされます"
            }
            LexerError::UnexpectedSkipEnd => {
                "対応する `[SKIPSTART]` のない `[SKIPEND]` は無視されます"
            }
            LexerError::CharacterAfterConditionalDirective => {
                "条件付きディレクティブの後ろの文字は無視されます"
            }
            LexerError::UnterminatedConditionalDirective => {
                "条件付きディレクティブの閉じる `]` がありません"
            }
        }
    }

    fn invalid_syntax(expected: &[&str]) -> String {
        match expected {
            [] => "構文エラー".to_owned(),
            [one] => format!("構文エラー: {one} が必要です"),
            _ => format!(
                "構文エラー: 次のいずれかが必要です: {}",
                expected.join(", ")
            ),
        }
    }

    fn token_name(name: &str) -> Option<&'static str> {
        TOKEN_NAMES
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| *t)
    }

    fn unclosed_block(open: &str, close: &str) -> String {
        format!("`{open}` が閉じられていません: `{close}` がありません")
    }

    fn unclosed_block_found(found: Found, close: &str, found_close: &str) -> String {
        match found {
            Found::EndOfFile => format!("`{close}` がないままファイルが終わっています"),
            Found::Function => format!("`{close}` がないまま関数が終わっています"),
            Found::Close(_) => format!("`{close}` ではなく `{found_close}` があります"),
            Found::Other => format!("ここに `{close}` が必要です"),
        }
    }

    fn semantic(err: &SemanticErrorKind) -> &'static str {
        match err {
            SemanticErrorKind::BreakOutsideLoop => "ループの外に `BREAK` があります",
            SemanticErrorKind::ContinueOutsideLoop => "ループの外に `CONTINUE` があります",
            SemanticErrorKind::ReturnInMethod => {
                "`#FUNCTION` / `#FUNCTIONS` の関数では `RETURN` を使えません"
            }
            SemanticErrorKind::ReturnFOutsideMethod => {
                "`RETURNF` は `#FUNCTION` / `#FUNCTIONS` の関数でしか使えません"
            }
        }
    }
}

pub(super) const TOKEN_NAMES: &[(&str, &str)] = &[
    ("<[IF] directive>", "<[IF] ディレクティブ>"),
    ("<[SKIPSTART] region>", "<[SKIPSTART] の範囲>"),
    ("<assignment right-hand side>", "<代入の右辺>"),
    ("<binary literal>", "<2進数リテラル>"),
    ("<callform command>", "<CALLFORM 系の命令>"),
    ("<closing \">", "<閉じる \">"),
    ("<closing \\@>", "<閉じる \\@>"),
    ("<comment>", "<コメント>"),
    ("<compound assign>", "<複合代入演算子>"),
    ("<continued line break>", "<行連結内の改行>"),
    ("<decimal literal>", "<10進数リテラル>"),
    ("<end of file>", "<ファイルの終わり>"),
    ("<event modifier>", "<イベント関数の属性>"),
    ("<exponent integer literal>", "<指数表記の整数リテラル>"),
    ("<form command>", "<FORM 系の命令>"),
    ("<form triple sigil>", "<FORM の3連記号>"),
    ("<goto command>", "<GOTO 系の命令>"),
    ("<hex literal>", "<16進数リテラル>"),
    ("<identifier>", "<識別子>"),
    ("<label trailing>", "<ラベル名の後ろの文字>"),
    ("<line terminator>", "<改行>"),
    ("<power of two literal>", "<2の累乗リテラル>"),
    ("<raw string command>", "<PRINT 系の命令>"),
    ("<raw string>", "<生の文字列>"),
    ("<single quote equal>", "<'=>"),
    ("<single quote literal command>", "<PRINTV 系の命令>"),
    ("<single quote literal>", "<' で始まる文字列>"),
    ("<storage specifier>", "<#DIM の保存指定>"),
    ("<string literal>", "<文字列リテラル>"),
    ("<{ line>", "<行連結の開始行 {>"),
    ("<} line>", "<行連結の終了行 }>"),
];
