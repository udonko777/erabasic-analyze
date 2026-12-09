//! A typed AST layer over the `lelwel-erabasic-ym` CST, in the spirit of
//! rust-analyzer's `ast` module: every typed node is a thin, `Copy` wrapper
//! around a `NodeRef` plus a borrow of the underlying `Cst`, and every
//! accessor returns `Option` so callers degrade gracefully wherever the
//! grammar is still incomplete (unrecognized content surfaces as
//! [`ErrorNode`]/[`Definition::Error`] instead of panicking).
//!
//! Struct and enum boilerplate is generated from `erabasic.ungram` via
//! `cargo xtask codegen` → `src/generated.rs`. Accessor methods live in the
//! sibling source files.

#[cfg(feature = "debug")]
pub mod debug;

mod expression;
mod file;
mod function;
#[rustfmt::skip]
pub mod generated;
mod node;
mod pre_processor;

pub use expression::OperatorToken;
pub use function::EndFunctionKeyword;
pub use generated::{
    Argument, BinaryExpr, DefineAttribute, Definition, DimDeclaration, DimInitializers, EmptyLine,
    ErrorNode, EventModifierAttribute, Expression, ExpressionList, File, Function, FunctionBody,
    InnerDefinitionKind, LineTermination, LocalSizeAttribute, MarkedLine, NumericLiteral,
    ParenExpr, PreProcessor, PreProcessorArguments, ReturnStatement, StringLiteral, TernaryExpr,
    UnaryExpr, VariableAccess,
};
pub use node::AstNode;
