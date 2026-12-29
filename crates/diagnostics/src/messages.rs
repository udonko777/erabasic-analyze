//! The text of diagnostic messages in each [`Locale`].
//!
//! Every locale implements [`Messages`], so a message missing in one of them
//! does not compile.

mod en;
mod ja;
mod zh_cn;

use semantics::SemanticErrorKind;
use syntax::lexer::LexerError;
use syntax::parser::{BlockKind, Found, ParseError};

use crate::Locale;

/// The messages of one locale.
trait Messages {
    /// The message of a lexer error.
    fn lexer(err: &LexerError) -> &'static str;

    /// The message of a grammar error, given what the parser expected
    /// instead, in the order the parser lists them (possibly none).
    fn invalid_syntax(expected: &[&str]) -> String;

    /// The name of a token the parser expected, such as `<identifier>`, in
    /// this locale. `None` keeps the name as the grammar spells it, as for
    /// the literal tokens such as `'IF'`.
    fn token_name(name: &str) -> Option<&'static str>;

    /// The message of a block left open: `open` (such as `IF`) has no
    /// matching `close` (such as `ENDIF`).
    fn unclosed_block(open: &str, close: &str) -> String;

    /// The label at where the closing keyword `close` should have come, given
    /// what came instead. `found_close` is the keyword found for
    /// [`Found::Close`].
    fn unclosed_block_found(found: Found, close: &str, found_close: &str) -> String;

    /// The message of a semantic error.
    fn semantic(err: &SemanticErrorKind) -> &'static str;
}

pub(crate) fn lexer(locale: Locale, err: &LexerError) -> &'static str {
    match locale {
        Locale::En => en::En::lexer(err),
        Locale::Ja => ja::Ja::lexer(err),
        Locale::ZhCn => zh_cn::ZhCn::lexer(err),
    }
}

/// The message of a parser error, in `locale`.
pub(crate) fn parse(locale: Locale, err: &ParseError) -> String {
    match locale {
        Locale::En => parse_in::<en::En>(err),
        Locale::Ja => parse_in::<ja::Ja>(err),
        Locale::ZhCn => parse_in::<zh_cn::ZhCn>(err),
    }
}

fn parse_in<M: Messages>(err: &ParseError) -> String {
    match err {
        ParseError::InvalidSyntax { expected } => {
            let expected: Vec<&str> = expected
                .iter()
                .map(|name| M::token_name(name).unwrap_or(name))
                .collect();
            M::invalid_syntax(&expected)
        }
        ParseError::UnclosedBlock { block, .. } => {
            M::unclosed_block(block.open_keyword(), block.close_keyword())
        }
    }
}

/// The label of a block left open at where its closing keyword should have
/// come, in `locale`.
pub(crate) fn unclosed_block_found(locale: Locale, block: BlockKind, found: Found) -> String {
    let close = block.close_keyword();
    let found_close = match found {
        Found::Close(other) => other.close_keyword(),
        _ => "",
    };
    match locale {
        Locale::En => en::En::unclosed_block_found(found, close, found_close),
        Locale::Ja => ja::Ja::unclosed_block_found(found, close, found_close),
        Locale::ZhCn => zh_cn::ZhCn::unclosed_block_found(found, close, found_close),
    }
}

/// The message of a semantic error, in `locale`.
pub(crate) fn semantic(locale: Locale, err: &SemanticErrorKind) -> &'static str {
    match locale {
        Locale::En => en::En::semantic(err),
        Locale::Ja => ja::Ja::semantic(err),
        Locale::ZhCn => zh_cn::ZhCn::semantic(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invalid_syntax(expected: &[&str]) -> ParseError {
        ParseError::InvalidSyntax {
            expected: expected.iter().map(|&n| n.to_owned()).collect(),
        }
    }

    /// The English messages are worded exactly as lelwel words them.
    #[test]
    fn english_parse_messages_are_unchanged() {
        assert_eq!(parse(Locale::En, &invalid_syntax(&[])), "invalid syntax");
        assert_eq!(
            parse(Locale::En, &invalid_syntax(&["<identifier>"])),
            "invalid syntax, expected: <identifier>"
        );
        assert_eq!(
            parse(
                Locale::En,
                &invalid_syntax(&["','", "<comment>", "<line terminator>", "'TO'"])
            ),
            "invalid syntax, expected one of: ',', <comment>, <line terminator>, 'TO'"
        );
    }

    #[test]
    fn translates_parse_messages() {
        assert_eq!(
            parse(Locale::Ja, &invalid_syntax(&["','", "<comment>", "'TO'"])),
            "構文エラー: 次のいずれかが必要です: ',', <コメント>, 'TO'"
        );
        assert_eq!(
            parse(Locale::Ja, &invalid_syntax(&["<identifier>"])),
            "構文エラー: <識別子> が必要です"
        );
        assert_eq!(parse(Locale::Ja, &invalid_syntax(&[])), "構文エラー");
    }

    #[test]
    fn unclosed_block_messages() {
        let err = ParseError::UnclosedBlock {
            block: BlockKind::If,
            open: 0..2,
            found: Found::Close(BlockKind::For),
        };
        assert_eq!(
            parse(Locale::En, &err),
            "`IF` is not closed: missing `ENDIF`"
        );
        assert_eq!(
            parse(Locale::Ja, &err),
            "`IF` が閉じられていません: `ENDIF` がありません"
        );
        assert_eq!(
            unclosed_block_found(Locale::En, BlockKind::If, Found::Close(BlockKind::For)),
            "`NEXT` found here instead of `ENDIF`"
        );
        assert_eq!(
            unclosed_block_found(Locale::Ja, BlockKind::Do, Found::EndOfFile),
            "`LOOP` がないままファイルが終わっています"
        );
    }

    /// The names of the tokens in the grammar that are described in words,
    /// such as `<identifier>` (unlike `'IF'` or `<{>`), and `<end of file>`,
    /// which lelwel adds.
    fn described_token_names() -> Vec<String> {
        let grammar = include_str!("../../syntax/src/erabasic_ym.llw");
        let mut names: Vec<String> = grammar
            .split('\'')
            .skip(1)
            .step_by(2)
            .filter(|s| s.starts_with('<') && s.ends_with('>'))
            .filter(|s| {
                s.split(|c: char| !c.is_ascii_lowercase())
                    .any(|word| word.len() >= 2)
            })
            // The grammar escapes `\` as `\\`, but the messages spell it `\`.
            .map(|s| s.replace("\\\\", "\\"))
            .collect();
        names.push("<end of file>".to_owned());
        names.sort();
        names.dedup();
        names
    }

    #[test]
    fn grammar_has_described_tokens() {
        let names = described_token_names();
        assert!(names.contains(&"<identifier>".to_owned()), "{names:?}");
        assert!(names.contains(&"<closing \\@>".to_owned()), "{names:?}");
    }

    #[test]
    fn every_described_token_is_translated() {
        for name in described_token_names() {
            assert!(ja::Ja::token_name(&name).is_some(), "ja: {name}");
            assert!(zh_cn::ZhCn::token_name(&name).is_some(), "zh-cn: {name}");
        }
    }

    #[test]
    fn translates_only_tokens_of_the_grammar() {
        let names = described_token_names();
        for name in ja::TOKEN_NAMES
            .iter()
            .chain(zh_cn::TOKEN_NAMES)
            .map(|(n, _)| n)
        {
            assert!(
                names.iter().any(|n| n == name),
                "not in the grammar: {name}"
            );
        }
    }
}
