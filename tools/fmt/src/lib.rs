//! Canonical junebug formatter and the sentence frontend the language server uses.
//!
//! v0.2 source that parses is reprinted by `jb-check`. v0.3 controlled-English
//! source is laid out here. Diagnostics for secrets, integer bounds, and
//! unknown sentences live next to that layout so the editor and the formatter
//! share one tokenization.

mod analyze;
mod layout;
mod lex;

pub use analyze::{analyze, Class, Diagnostic, Report, SemToken, TOKEN_MODIFIERS, TOKEN_TYPES};
pub use layout::{format_source, FmtError};
