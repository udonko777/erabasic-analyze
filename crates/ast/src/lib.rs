//! A typed AST layer over the `syntax` CST, in the spirit of
//! rust-analyzer's `ast` module: every typed node is a thin, `Copy` wrapper
//! around a `NodeRef` plus a borrow of the underlying `Cst`, and every
//! accessor returns `Option` so callers degrade gracefully wherever the
//! grammar is still incomplete (unrecognized content surfaces as
//! [`ErrorNode`]/[`InnerDefinitionKind::Error`] instead of panicking).
//!
//! Struct and enum boilerplate is generated from `erabasic.ungram` via
//! `cargo xtask codegen` → `src/generated.rs`. Accessor methods live in the
//! sibling source files.

#[cfg(feature = "debug")]
pub mod debug;

mod control_structure;
mod expression;
mod file;
mod function;
mod name;
#[rustfmt::skip]
pub mod generated;
mod node;
mod pre_processor;
mod statement;

pub use expression::{BinaryOp, PostfixOp, UnaryOp};
pub use function::EndFunctionKeyword;
pub use generated::*;
pub use node::AstNode;
pub use pre_processor::{DimKind, EventModifier, LocalSizeKind};
pub use statement::CompoundAssignOp;
