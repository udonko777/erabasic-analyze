mod error;

use super::lexer::{ErrorSink, LexerError, Token, tokenize};
use crate::model::Severity;

pub use error::{BlockKind, Found, ParseError};

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

impl<'a> ParserCallbacks<'a> for Parser<'a> {
    type Diagnostic = SyntaxError;
    type Context = (); // TODO: add context information to the parser if required

    fn create_tokens(
        _context: &mut Self::Context,
        source: &'a str,
        diags: &mut Vec<Self::Diagnostic>,
    ) -> (Vec<Token>, Vec<Span>) {
        let mut lex_errors = ErrorSink::default();
        let tokens = tokenize(source, &mut lex_errors);
        diags.extend(
            lex_errors
                .into_iter()
                .map(|(kind, span)| SyntaxError::Lex { kind, span }),
        );
        tokens
    }

    fn create_diagnostic(&self, span: Span, message: String) -> Self::Diagnostic {
        // The messages are literals of the generated parser, all in a format
        // `from_message` understands.
        let kind = ParseError::from_message(&message)
            .unwrap_or_else(|| panic!("unknown parser message: {message}"));
        SyntaxError::Parse { kind, span }
    }

    /// Whether the next line is empty: an optional comment, possibly after
    /// `;!;` / `;#;` markers.
    fn predicate_single_line_if_1(&self) -> bool {
        let mut i = 0;
        while matches!(
            self.peek(i),
            Token::NotCommentMarker | Token::DebugCommentMarker
        ) {
            i += 1;
        }
        matches!(self.peek(i), Token::Comment | Token::LineTerminator)
    }

    /// Whether the `,` at the current token is followed by another clause
    /// rather than ending the line (a trailing comma, as in `CASE 1,`).
    fn predicate_case_head_1(&self) -> bool {
        !matches!(self.peek(1), Token::Comment | Token::LineTerminator)
    }

    fn create_node_block_if(&mut self, node: NodeRef, diags: &mut Vec<SyntaxError>) {
        self.check_block_closed(node, BlockKind::If, diags);
    }

    fn create_node_block_select_case(&mut self, node: NodeRef, diags: &mut Vec<SyntaxError>) {
        self.check_block_closed(node, BlockKind::SelectCase, diags);
    }

    fn create_node_block_repeat(&mut self, node: NodeRef, diags: &mut Vec<SyntaxError>) {
        self.check_block_closed(node, BlockKind::Repeat, diags);
    }

    fn create_node_block_for_next(&mut self, node: NodeRef, diags: &mut Vec<SyntaxError>) {
        self.check_block_closed(node, BlockKind::For, diags);
    }

    fn create_node_block_while_wend(&mut self, node: NodeRef, diags: &mut Vec<SyntaxError>) {
        self.check_block_closed(node, BlockKind::While, diags);
    }

    fn create_node_block_do_loop(&mut self, node: NodeRef, diags: &mut Vec<SyntaxError>) {
        self.check_block_closed(node, BlockKind::Do, diags);
    }
}

/// The grammar of a block: its opening and closing keywords, and the rule of
/// its closing line.
struct BlockGrammar {
    open: Token,
    close: Token,
    end_rule: Rule,
}

impl BlockKind {
    fn grammar(self) -> BlockGrammar {
        let (open, close, end_rule) = match self {
            Self::If => (Token::If, Token::EndIf, Rule::IfEnd),
            Self::SelectCase => (Token::SelectCase, Token::EndSelect, Rule::SelectCaseEnd),
            Self::Repeat => (Token::Repeat, Token::Rend, Rule::RepeatEnd),
            Self::For => (Token::For, Token::Next, Rule::ForEnd),
            Self::While => (Token::While, Token::Wend, Rule::WhileEnd),
            Self::Do => (Token::Do, Token::Loop, Rule::DoEnd),
        };
        BlockGrammar {
            open,
            close,
            end_rule,
        }
    }

    /// The block that `token` closes, if it is a closing keyword.
    fn closed_by(token: Token) -> Option<Self> {
        Some(match token {
            Token::EndIf => Self::If,
            Token::EndSelect => Self::SelectCase,
            Token::Rend => Self::Repeat,
            Token::Next => Self::For,
            Token::Wend => Self::While,
            Token::Loop => Self::Do,
            _ => return None,
        })
    }
}

impl Parser<'_> {
    /// Reports the block `node` of kind `block`, just closed, if its closing
    /// keyword is missing.
    ///
    /// The generated parser has then reported a generic error where it found
    /// something else, and not moved on since: the current token is still
    /// where the closing keyword should be. That error, listing what may come
    /// there, is replaced by one naming the block. A nested unclosed block
    /// has already replaced it, so each block left open is reported once.
    ///
    /// This relies on how lelwel recovers; the fixtures under
    /// `fixtures/errors/unclosed_*` pin the result.
    fn check_block_closed(&self, node: NodeRef, block: BlockKind, diags: &mut Vec<SyntaxError>) {
        let grammar = block.grammar();
        let closed = self
            .cst
            .children(node)
            .filter(|&child| self.cst.match_rule(child, grammar.end_rule))
            .last()
            .is_some_and(|end| {
                self.cst
                    .children(end)
                    .any(|child| self.cst.match_token(child, grammar.close).is_some())
            });
        if closed {
            return;
        }
        let Some(open) = self.find_token(node, grammar.open) else {
            return;
        };

        let span = self.span();
        let close = block.close_keyword();
        // lelwel quotes a keyword in a list of tokens (`'ENDIF'`), not alone (`ENDIF`).
        let quoted = format!("'{close}'");
        if let Some(SyntaxError::Parse {
            kind: ParseError::InvalidSyntax { expected },
            span: last,
        }) = diags.last()
            && *last == span
            && expected.iter().any(|e| *e == quoted || e == close)
        {
            diags.pop();
        }

        let found = match self.current {
            Token::EOF => Found::EndOfFile,
            Token::At => Found::Function,
            token => BlockKind::closed_by(token).map_or(Found::Other, Found::Close),
        };
        diags.push(SyntaxError::Parse {
            kind: ParseError::UnclosedBlock { block, open, found },
            span,
        });
    }

    /// The span of the first `token` in `node`, depth first.
    fn find_token(&self, node: NodeRef, token: Token) -> Option<Span> {
        self.cst
            .children(node)
            .find_map(|child| match self.cst.get(child) {
                Node::Token(..) => self.cst.match_token(child, token).map(|(_, span)| span),
                Node::Rule(..) => self.find_token(child, token),
            })
    }
}

/// An error found while lexing or parsing.
///
/// Lexer and parser errors share one type because the generated parser
/// collects both into the same list.
#[derive(Debug, Clone, PartialEq)]
pub enum SyntaxError {
    Lex { kind: LexerError, span: Span },
    Parse { kind: ParseError, span: Span },
}

impl SyntaxError {
    pub fn span(&self) -> &Span {
        match self {
            Self::Lex { span, .. } | Self::Parse { span, .. } => span,
        }
    }

    pub fn severity(&self) -> Severity {
        match self {
            Self::Lex { kind, .. } => kind.severity(),
            Self::Parse { kind, .. } => kind.severity(),
        }
    }
}
