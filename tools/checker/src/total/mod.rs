//! Total operator semantics (SPEC v0.2, JCP-0004).
//!
//! `types` is the compile-time pass: `Bool` operands, `try` / `or else`
//! result types, and `Map` / `Set` keys. `eval` is the value pass for the
//! same rules. Both are the frontend, not a throwaway interpreter.

mod eval;
mod golden;
mod types;

pub use golden::suite;
pub use types::analyze;
