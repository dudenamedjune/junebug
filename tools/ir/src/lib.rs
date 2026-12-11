//! Backend-neutral typed IR.
//!
//! The frontend stops here: lexer, parser, type checker, then this IR.
//! A later code generator (or any other backend) reads `Module`.
//! This crate does not name a code generator, a pointer width, or a calling convention.
//! Integer arithmetic ops are the checked forms. There is no unchecked twin.

#![forbid(unsafe_code)]

mod ir;
mod lower;
mod ty;
mod verify;

pub use ir::{Adapter, Block, BlockId, Func, Inst, Module, Op, Span, Term, Value};
pub use lower::{compile, Compiled, FrontError};
pub use ty::{fmt_ty, Ty, TypeBody, TypeDef};
pub use verify::{verify, VerifyError};

/// Token text for a source file. A frontend stage of its own.
pub fn lex_snapshot(src: &str) -> Result<String, FrontError> {
    lower::lex_snapshot(src)
}

/// Parse tree as sorted JSON. A frontend stage of its own.
pub fn parse_snapshot(src: &str) -> Result<String, FrontError> {
    lower::parse_snapshot(src)
}
