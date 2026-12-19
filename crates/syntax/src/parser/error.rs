use crate::model::{Severity, Span};

/// An error found by the parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// The generic grammar error of the generated parser: the current token
    /// is none of the tokens that may come here.
    InvalidSyntax {
        /// The tokens that may come here, named as in the grammar (such as
        /// `'IF'` or `<identifier>`), in the order the parser lists them.
        /// Possibly empty.
        expected: Vec<String>,
    },
    /// A block was not closed: the token where its closing keyword should
    /// have come (the diagnostic's span) is something else, such as the end
    /// of the function or another block's closing keyword.
    UnclosedBlock {
        /// The kind of the block.
        block: BlockKind,
        /// The keyword that opened the block, such as `IF`.
        open: Span,
        /// What came instead of the closing keyword.
        found: Found,
    },
}

/// The kinds of block that a closing keyword ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    /// `IF` ... `ENDIF`
    If,
    /// `SELECTCASE` ... `ENDSELECT`
    SelectCase,
    /// `REPEAT` ... `REND`
    Repeat,
    /// `FOR` ... `NEXT`
    For,
    /// `WHILE` ... `WEND`
    While,
    /// `DO` ... `LOOP`
    Do,
}

impl BlockKind {
    /// The keyword that opens the block, such as `IF`.
    pub fn open_keyword(self) -> &'static str {
        match self {
            Self::If => "IF",
            Self::SelectCase => "SELECTCASE",
            Self::Repeat => "REPEAT",
            Self::For => "FOR",
            Self::While => "WHILE",
            Self::Do => "DO",
        }
    }

    /// The keyword that closes the block, such as `ENDIF`.
    pub fn close_keyword(self) -> &'static str {
        match self {
            Self::If => "ENDIF",
            Self::SelectCase => "ENDSELECT",
            Self::Repeat => "REND",
            Self::For => "NEXT",
            Self::While => "WEND",
            Self::Do => "LOOP",
        }
    }
}

/// What came where a block's closing keyword should have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    /// The end of the file.
    EndOfFile,
    /// The next function, at its `@`.
    Function,
    /// The closing keyword of another kind of block, such as `NEXT` for an `IF`.
    Close(BlockKind),
    /// Anything else.
    Other,
}

impl ParseError {
    /// How serious the error is.
    pub fn severity(&self) -> Severity {
        match self {
            Self::InvalidSyntax { .. } | Self::UnclosedBlock { .. } => Severity::Error,
        }
    }

    /// The error a message of the generated parser stands for, or `None` if
    /// `message` is not one.
    ///
    /// lelwel builds the message from what was expected, as `invalid syntax`,
    /// `invalid syntax, expected: A` or `invalid syntax, expected one of: A, B`.
    pub(super) fn from_message(message: &str) -> Option<Self> {
        // No token name contains `, `, so it only separates them. A comma token
        // is spelled `','`.
        let expected = if message == "invalid syntax" {
            Vec::new()
        } else if let Some(rest) = message.strip_prefix("invalid syntax, expected one of: ") {
            rest.split(", ").map(str::to_owned).collect()
        } else {
            let rest = message.strip_prefix("invalid syntax, expected: ")?;
            vec![rest.to_owned()]
        };
        Some(Self::InvalidSyntax { expected })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expected(names: &[&str]) -> Option<ParseError> {
        Some(ParseError::InvalidSyntax {
            expected: names.iter().map(|&n| n.to_owned()).collect(),
        })
    }

    #[test]
    fn splits_messages() {
        assert_eq!(ParseError::from_message("invalid syntax"), expected(&[]));
        assert_eq!(
            ParseError::from_message("invalid syntax, expected: <identifier>"),
            expected(&["<identifier>"])
        );
        assert_eq!(
            ParseError::from_message("invalid syntax, expected one of: ',', <comment>, 'TO'"),
            expected(&["','", "<comment>", "'TO'"])
        );
        assert_eq!(ParseError::from_message("something else"), None);
    }

    /// Every message the generated parser can give is understood.
    #[test]
    fn understands_every_generated_message() {
        let generated = include_str!(concat!(env!("OUT_DIR"), "/generated.rs"));
        let mut count = 0;
        // Each `err![parser, "…"]` call, possibly over several lines; the
        // macro definition itself passes `$msg` and has no literal.
        for call in generated.split("err![").skip(1) {
            let (_, rest) = call.split_once(',').expect("err! without arguments");
            let Some(rest) = rest.trim_start().strip_prefix('"') else {
                continue;
            };
            let message = unescape_literal(rest);
            assert!(
                ParseError::from_message(&message).is_some(),
                "not understood: {message}"
            );
            count += 1;
        }
        assert!(count > 0, "no messages found");
    }

    /// The text of the Rust string literal that `rest` starts with, after its
    /// opening `"`. lelwel only escapes with a `\` before one character.
    fn unescape_literal(rest: &str) -> String {
        let mut text = String::new();
        let mut chars = rest.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => return text,
                '\\' => text.push(chars.next().expect("unterminated message")),
                _ => text.push(c),
            }
        }
        panic!("unterminated message");
    }
}
