pub mod check;
pub mod english;
pub mod lex;
pub mod shadow;
pub mod node;
pub mod parse;
pub mod print;
pub mod total;

pub use parse::{parse, ParseError};

/// Parser entry for a fuzz target. Invalid UTF-8 and parse errors return.
/// A panic is a bug: callers do not catch it.
pub fn fuzz_parse(data: &[u8]) {
    let Ok(src) = std::str::from_utf8(data) else {
        return;
    };
    if let Ok(tree) = parse(src) {
        let _ = tree.to_json();
    }
}
