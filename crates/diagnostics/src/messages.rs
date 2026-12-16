//! The text of diagnostic messages in each [`Locale`].
//!
//! Every locale implements [`Messages`], so a message missing in one of them
//! does not compile.

mod en;
mod ja;
mod zh_cn;

use syntax::lexer::LexerError;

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
}

pub(crate) fn lexer(locale: Locale, err: &LexerError) -> &'static str {
    match locale {
        Locale::En => en::En::lexer(err),
        Locale::Ja => ja::Ja::lexer(err),
        Locale::ZhCn => zh_cn::ZhCn::lexer(err),
    }
}

/// Translates a grammar error message of the generated parser.
///
/// lelwel builds the message from what was expected, as `invalid syntax`,
/// `invalid syntax, expected: A` or `invalid syntax, expected one of: A, B`.
/// It is split back into that list to say it in `locale`. A message of any
/// other form is returned as is.
pub(crate) fn parse(locale: Locale, message: &str) -> String {
    match locale {
        Locale::En => translate_parse::<en::En>(message),
        Locale::Ja => translate_parse::<ja::Ja>(message),
        Locale::ZhCn => translate_parse::<zh_cn::ZhCn>(message),
    }
}

fn translate_parse<M: Messages>(message: &str) -> String {
    let Some(expected) = split_parse_message(message) else {
        return message.to_owned();
    };
    let expected: Vec<&str> = expected
        .into_iter()
        .map(|name| M::token_name(name).unwrap_or(name))
        .collect();
    M::invalid_syntax(&expected)
}

/// The expected tokens of a lelwel grammar error message, or `None` if
/// `message` is not one.
fn split_parse_message(message: &str) -> Option<Vec<&str>> {
    // No token name contains `, `, so it only separates them. A comma token
    // is spelled `','`.
    if message == "invalid syntax" {
        Some(Vec::new())
    } else if let Some(rest) = message.strip_prefix("invalid syntax, expected one of: ") {
        Some(rest.split(", ").collect())
    } else {
        let rest = message.strip_prefix("invalid syntax, expected: ")?;
        Some(vec![rest])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_parse_messages() {
        assert_eq!(split_parse_message("invalid syntax"), Some(vec![]));
        assert_eq!(
            split_parse_message("invalid syntax, expected: <identifier>"),
            Some(vec!["<identifier>"])
        );
        assert_eq!(
            split_parse_message("invalid syntax, expected one of: ',', <comment>, 'TO'"),
            Some(vec!["','", "<comment>", "'TO'"])
        );
        assert_eq!(split_parse_message("something else"), None);
    }

    #[test]
    fn english_parse_messages_are_unchanged() {
        for message in [
            "invalid syntax",
            "invalid syntax, expected: <identifier>",
            "invalid syntax, expected one of: ',', <comment>, <line terminator>, 'TO'",
            "something else",
        ] {
            assert_eq!(parse(Locale::En, message), message);
        }
    }

    #[test]
    fn translates_parse_messages() {
        assert_eq!(
            parse(
                Locale::Ja,
                "invalid syntax, expected one of: ',', <comment>, 'TO'"
            ),
            "構文エラー: 次のいずれかが必要です: ',', <コメント>, 'TO'"
        );
        assert_eq!(
            parse(Locale::Ja, "invalid syntax, expected: <identifier>"),
            "構文エラー: <識別子> が必要です"
        );
        assert_eq!(parse(Locale::Ja, "invalid syntax"), "構文エラー");
        assert_eq!(parse(Locale::Ja, "something else"), "something else");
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
