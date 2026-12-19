//! Reports a block left without its closing keyword, such as an `IF` without
//! `ENDIF`, called by `ParserCallbacks::create_node_block_*`.

use super::{BlockKind, Found, Node, NodeRef, ParseError, Parser, Rule, Span, SyntaxError};
use crate::lexer::Token;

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
    pub(super) fn check_block_closed(
        &self,
        node: NodeRef,
        block: BlockKind,
        diags: &mut Vec<SyntaxError>,
    ) {
        let grammar = block.grammar();
        if self.has_closing_keyword(node, &grammar) {
            return;
        }
        let Some(open) = self.find_token(node, grammar.open) else {
            return;
        };

        let span = self.span();
        if is_generic_error_for(diags.last(), &span, block) {
            diags.pop();
        }
        diags.push(SyntaxError::Parse {
            kind: ParseError::UnclosedBlock {
                block,
                open,
                found: self.found_instead_of_close(),
            },
            span,
        });
    }

    /// Whether the last closing line of `node` holds the closing keyword.
    ///
    /// The closing line's node is created even when its keyword is missing,
    /// so finding the node is not enough.
    fn has_closing_keyword(&self, node: NodeRef, grammar: &BlockGrammar) -> bool {
        let Some(end) = self
            .cst
            .children(node)
            .filter(|&child| self.cst.match_rule(child, grammar.end_rule))
            .last()
        else {
            return false;
        };
        self.cst
            .children(end)
            .any(|child| self.cst.match_token(child, grammar.close).is_some())
    }

    /// What the current token, standing where a closing keyword should be, is.
    fn found_instead_of_close(&self) -> Found {
        match self.current {
            Token::EOF => Found::EndOfFile,
            Token::At => Found::Function,
            token => match BlockKind::closed_by(token) {
                Some(other) => Found::Close(other),
                None => Found::Other,
            },
        }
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

/// Whether `diag` is the generic error the generated parser reported at
/// `span` for the missing closing keyword of `block`.
fn is_generic_error_for(diag: Option<&SyntaxError>, span: &Span, block: BlockKind) -> bool {
    let Some(SyntaxError::Parse {
        kind: ParseError::InvalidSyntax { expected },
        span: diag_span,
    }) = diag
    else {
        return false;
    };
    let close = block.close_keyword();
    // lelwel quotes a keyword in a list of tokens (`'ENDIF'`), not alone (`ENDIF`).
    let quoted = format!("'{close}'");
    diag_span == span && expected.iter().any(|e| *e == quoted || e == close)
}
