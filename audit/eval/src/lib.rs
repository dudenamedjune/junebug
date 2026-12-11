//! Minimal junebug v0.1.2 operator model, written from SPEC.md.
//!
//! `tools/` parses, formats and checks profiles. It does not evaluate
//! expressions (`tools/conformance.py` says no junebug interpreter exists).
//! This crate is the reference used by the audit: a classifier that cites
//! the spec, and an evaluator that returns a value only where the spec
//! states one.

pub mod eval;
pub mod expr;
pub mod extract;
pub mod fuzz;
pub mod grid;
pub mod lower;

pub use eval::{ieee_eq, ieee_f64, ieee_ordered, run_proofs, ProofCounts, SpecResult, Value};
pub use extract::{extract, Extracted};
pub use grid::{build_grid, classify, classify_mixed, gap_catalog, Grid, TYPES};
