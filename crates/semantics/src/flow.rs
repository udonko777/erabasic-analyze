//! Control flow: loops and what may leave a function.

use ast::{
    AnyNode, AstNode as _, CommandOthers, EndFunctionKeyword, EventModifier, Function,
    FunctionBody, InnerDefinitionKind, PreProcessor, ReturnStatement,
};
use syntax::lexer::Token;
use syntax::model::Span;

use crate::{SemanticError, SemanticErrorKind};

pub(crate) fn check(function: &Function<'_>, errors: &mut Vec<SemanticError>) {
    let Some(body) = function.body() else {
        return;
    };
    let mut checker = Checker {
        kind: FunctionKind::of(function, &body),
        loop_seen: false,
        errors,
    };
    checker.visit(body.into());
}

/// How a function returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FunctionKind {
    /// Called by `CALL` and the like; returns with `RETURN`.
    Procedure,
    /// `#FUNCTION` / `#FUNCTIONS`: called in expressions; returns with `RETURNF`.
    Method,
    /// Depends on a `[IF]` directive or on debug mode, or the attribute is
    /// misplaced.
    Unknown,
}

impl FunctionKind {
    fn of(function: &Function<'_>, body: &FunctionBody<'_>) -> Self {
        let mut attribute = None;
        let mut first_statement = None;
        for line in body.inner_definitions() {
            // `;!;` lines are ordinary code; `;#;` lines only exist in debug mode.
            let (line, debug_only) = match line {
                InnerDefinitionKind::MarkedLine(marked) => match marked.line() {
                    Some(inner) => (inner, marked.is_debug()),
                    None => continue,
                },
                line => (line, false),
            };
            match line {
                InnerDefinitionKind::PreProcessor(PreProcessor::EventModifier(modifier)) => {
                    if !matches!(
                        modifier.modifier(),
                        Some(EventModifier::Function | EventModifier::Functions)
                    ) {
                        continue;
                    }
                    // Emuera ignores an attribute after a statement.
                    if debug_only || first_statement.is_some() {
                        return Self::Unknown;
                    }
                    attribute.get_or_insert(modifier.span());
                }
                InnerDefinitionKind::PreProcessor(_) => {}
                line => {
                    first_statement.get_or_insert(line.span().start);
                }
            }
        }
        if attribute.is_none() {
            return Self::Procedure;
        }
        let head_end = first_statement.unwrap_or(body.span().end);
        if has_conditional_directive(function, body, head_end) {
            Self::Unknown
        } else {
            Self::Method
        }
    }
}

/// Whether an `[IF]`-like directive comes between the `@` line and `end`.
fn has_conditional_directive(function: &Function<'_>, body: &FunctionBody<'_>, end: usize) -> bool {
    let cst = function.cst();
    cst.children(function.syntax())
        .chain(cst.children(body.syntax()))
        .filter_map(|node| cst.match_token(node, Token::ConditionalDirective))
        .any(|(_, span)| span.start < end)
}

struct Checker<'e> {
    kind: FunctionKind,
    /// Whether a loop (or a `CATCH`) started earlier in the function, closed or
    /// not.
    ///
    /// Emuera accepts a `BREAK` / `CONTINUE` after a closed loop: it takes the
    /// last block it matched for the one to leave. So this is all that matters.
    loop_seen: bool,
    errors: &'e mut Vec<SemanticError>,
}

impl Checker<'_> {
    /// Visits `node` and everything below it, in document order.
    fn visit(&mut self, node: AnyNode<'_>) {
        match &node {
            AnyNode::BlockRepeat(_)
            | AnyNode::BlockForNext(_)
            | AnyNode::BlockWhileWend(_)
            | AnyNode::BlockDoLoop(_) => {
                self.loop_seen = true;
            }
            AnyNode::CommandOthers(command) => self.command(command),
            AnyNode::ReturnStatement(statement) => self.return_statement(statement),
            _ => {}
        }
        self.visit_children(&node);
    }

    fn visit_children(&mut self, node: &AnyNode<'_>) {
        for child in node.child_nodes() {
            self.visit(child);
        }
    }

    fn command(&mut self, command: &CommandOthers<'_>) {
        let (Some(name), Some(token)) = (command.name(), command.name_token()) else {
            return;
        };
        let kind = match name {
            "BREAK" => SemanticErrorKind::BreakOutsideLoop,
            "CONTINUE" => SemanticErrorKind::ContinueOutsideLoop,
            // Blocks that Emuera matches too, so they count like a loop.
            "CATCH" | "ENDCATCH" => {
                self.loop_seen = true;
                return;
            }
            _ => return,
        };
        if !self.loop_seen {
            self.report(kind, command.cst().span(token));
        }
    }

    fn return_statement(&mut self, statement: &ReturnStatement<'_>) {
        let kind = match (statement.keyword(), self.kind) {
            (Some(EndFunctionKeyword::Return), FunctionKind::Method) => {
                SemanticErrorKind::ReturnInMethod
            }
            (Some(EndFunctionKeyword::ReturnF), FunctionKind::Procedure) => {
                SemanticErrorKind::ReturnFOutsideMethod
            }
            _ => return,
        };
        if let Some(token) = statement.keyword_token() {
            self.report(kind, statement.cst().span(token));
        }
    }

    fn report(&mut self, kind: SemanticErrorKind, span: Span) {
        self.errors.push(SemanticError { kind, span });
    }
}
