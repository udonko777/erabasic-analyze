//! A typed AST layer over the `lelwel-erabasic-ym` CST, in the spirit of
//! rust-analyzer's `ast` module: every typed node is a thin, `Copy` wrapper
//! around a `NodeRef` plus a borrow of the underlying `Cst`, and every
//! accessor returns `Option` so callers degrade gracefully wherever the
//! grammar is still incomplete (unrecognized content surfaces as
//! [`node::ErrorNode`]/[`file::Definition::Error`] instead of panicking).

pub mod debug;
mod expression;
mod file;
mod function;
mod node;
mod pre_processor;

pub use expression::{
    BinaryExpr, Expression, ExpressionList, NumericLiteral, OperatorToken, ParenExpr, StringLiteral, TernaryExpr,
    UnaryExpr, VariableAccess,
};
pub use file::{Definition, File};
pub use function::{
    Argument, EmptyLine, EndFunctionKeyword, Function, FunctionBody, InnerDefinition, InnerDefinitionKind,
    LineTermination, ReturnStatement,
};
pub use node::{AstNode, ErrorNode};
pub use pre_processor::{
    DefineAttribute, DimDeclaration, DimInitializers, EventModifierAttribute, LocalSizeAttribute,
    PreProcessor, PreProcessorArguments, PreProcessorSpecialComment,
};
