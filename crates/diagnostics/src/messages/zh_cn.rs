//! Simplified Chinese messages.
//!
//! Nobody checks the quality of these messages: they may read unnaturally or
//! be wrong. Corrections are welcome.

use semantics::SemanticErrorKind;
use syntax::lexer::LexerError;
use syntax::parser::Found;

use super::Messages;

pub(super) struct ZhCn;

impl Messages for ZhCn {
    fn lexer(err: &LexerError) -> &'static str {
        match err {
            LexerError::Invalid => "无效的标记",
            LexerError::UnterminatedString => "字符串未闭合",
            LexerError::MissingCharacterAfterEscape => "转义字符后缺少字符",
            LexerError::UnterminatedFormString => "格式化字符串未闭合：缺少结尾的 `\"`",
            LexerError::UnterminatedFormPercent => "缺少结尾的 `%`",
            LexerError::UnterminatedFormBrace => "缺少结尾的 `}`",
            LexerError::MissingYenAtQuestion => "`\\@` 的条件后缺少 `?`",
            LexerError::UnterminatedYenAt => "缺少结尾的 `\\@`",
            LexerError::MissingYenAtHash => "`\\@` 中缺少 `#`；条件为假时视为空字符串",
            LexerError::UnexpectedContinuationEnd => "续行块之外出现了 `}`",
            LexerError::CharacterAfterContinuation => "续行块的起始行只能包含 `{`",
            LexerError::UnexpectedContinuation => "续行块不能嵌套",
            LexerError::CharacterAfterContinuationEnd => "续行块的结束行只能包含 `}`",
            LexerError::NotCloseLineContinuation => "续行块未闭合：缺少结束行 `}`",
            LexerError::UnterminatedRenameRef => "缺少结尾的 `]]`",
            LexerError::CharacterAfterSkipDirective => {
                "`[SKIPSTART]` / `[SKIPEND]` 指令后的字符将被忽略"
            }
            LexerError::UnterminatedSkip => {
                "`[SKIPSTART]` 未闭合：缺少 `[SKIPEND]`，文件的其余部分将被跳过"
            }
            LexerError::UnexpectedSkipEnd => "没有对应 `[SKIPSTART]` 的 `[SKIPEND]` 将被忽略",
            LexerError::CharacterAfterConditionalDirective => "条件指令后的字符将被忽略",
            LexerError::UnterminatedConditionalDirective => "条件指令缺少结尾的 `]`",
        }
    }

    fn invalid_syntax(expected: &[&str]) -> String {
        match expected {
            [] => "语法错误".to_owned(),
            [one] => format!("语法错误：应为 {one}"),
            _ => format!("语法错误：应为以下之一：{}", expected.join(", ")),
        }
    }

    fn token_name(name: &str) -> Option<&'static str> {
        TOKEN_NAMES
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| *t)
    }

    fn unclosed_block(open: &str, close: &str) -> String {
        format!("`{open}` 未闭合：缺少 `{close}`")
    }

    fn unclosed_block_found(found: Found, close: &str, found_close: &str) -> String {
        match found {
            Found::EndOfFile => format!("文件在此结束，缺少 `{close}`"),
            Found::Function => format!("函数在此结束，缺少 `{close}`"),
            Found::Close(_) => format!("此处应为 `{close}`，却出现了 `{found_close}`"),
            Found::Other => format!("此处应为 `{close}`"),
        }
    }

    fn semantic(err: &SemanticErrorKind) -> &'static str {
        match err {
            SemanticErrorKind::BreakOutsideLoop => "循环之外出现了 `BREAK`",
            SemanticErrorKind::ContinueOutsideLoop => "循环之外出现了 `CONTINUE`",
            SemanticErrorKind::ReturnInMethod => {
                "`#FUNCTION` / `#FUNCTIONS` 函数中不能使用 `RETURN`"
            }
            SemanticErrorKind::ReturnFOutsideMethod => {
                "`RETURNF` 只能在 `#FUNCTION` / `#FUNCTIONS` 函数中使用"
            }
        }
    }
}

pub(super) const TOKEN_NAMES: &[(&str, &str)] = &[
    ("<[IF] directive>", "<[IF] 指令>"),
    ("<[SKIPSTART] region>", "<[SKIPSTART] 区域>"),
    ("<assignment right-hand side>", "<赋值右侧>"),
    ("<binary literal>", "<二进制字面量>"),
    ("<callform command>", "<CALLFORM 类命令>"),
    ("<closing \">", "<结尾的 \">"),
    ("<closing \\@>", "<结尾的 \\@>"),
    ("<comment>", "<注释>"),
    ("<compound assign>", "<复合赋值运算符>"),
    ("<continued line break>", "<续行块内的换行>"),
    ("<decimal literal>", "<十进制字面量>"),
    ("<end of file>", "<文件结尾>"),
    ("<event modifier>", "<事件函数属性>"),
    ("<exponent integer literal>", "<指数形式整数字面量>"),
    ("<form command>", "<FORM 类命令>"),
    ("<form triple sigil>", "<FORM 三连符号>"),
    ("<goto command>", "<GOTO 类命令>"),
    ("<hex literal>", "<十六进制字面量>"),
    ("<identifier>", "<标识符>"),
    ("<label trailing>", "<标签名后的字符>"),
    ("<line terminator>", "<换行>"),
    ("<power of two literal>", "<2 的幂字面量>"),
    ("<raw string command>", "<PRINT 类命令>"),
    ("<raw string>", "<原始字符串>"),
    ("<single quote equal>", "<'=>"),
    ("<single quote literal command>", "<PRINTV 类命令>"),
    ("<single quote literal>", "<以 ' 开头的字符串>"),
    ("<storage specifier>", "<#DIM 存储说明符>"),
    ("<string literal>", "<字符串字面量>"),
    ("<{ line>", "<续行块起始行 {>"),
    ("<} line>", "<续行块结束行 }>"),
];
