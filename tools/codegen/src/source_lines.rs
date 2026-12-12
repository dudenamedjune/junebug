//! Map frontend span lines onto the `.jb` file the programmer wrote.
//!
//! The type checker lowers controlled English into a canonical program before
//! it records spans. That program inserts `to main` and may fold a pipeline
//! into fewer lines, so a span line is not always the line in `main.jb`.
//! This module rebuilds that correspondence for the statement forms used by
//! the example programs (`Say`, `Remember`, and `From` pipelines) and leaves
//! every other program on the span line the frontend recorded.
//!
//! A pipeline's steps share the canonical statement's opening line when the
//! frontend only stored that line, so `Keep` / `Order` / `Write` on later
//! source lines stay on the `From` line. A one-step pipeline is one canonical
//! line and is reported on the step (`Count each word`), which is where the
//! lambda body is.

use jb_ir::{Module, Span, Term};
use std::collections::BTreeMap;

/// Source line a frontend span line should name. Unknown programs return `canon`.
pub fn debug_source_line(src: &str, canon: u32) -> u32 {
    match correspondence(src) {
        Some(map) => map.get(&canon).copied().unwrap_or(canon),
        None => canon,
    }
}

pub fn apply(module: &mut Module, src: &str) {
    let Some(map) = correspondence(src) else {
        return;
    };
    for func in &mut module.funcs {
        rewrite(&map, &mut func.span);
        for block in &mut func.blocks {
            for inst in &mut block.insts {
                rewrite(&map, &mut inst.span);
            }
            if let Term::Panic { span, .. } = &mut block.term {
                rewrite(&map, span);
            }
        }
    }
}

fn rewrite(map: &BTreeMap<u32, u32>, span: &mut Span) {
    if let Some(line) = map.get(&span.line) {
        span.line = *line;
    }
}

fn correspondence(src: &str) -> Option<BTreeMap<u32, u32>> {
    if !is_controlled(src) {
        return None;
    }
    let rows = rows(src);
    let mut i = 0;
    let mut canon = 1u32;
    let mut map = BTreeMap::new();
    while i < rows.len() && rows[i].comment {
        map.insert(canon, rows[i].line);
        canon += 1;
        i += 1;
    }
    if i >= rows.len() {
        return Some(map);
    }
    if rows[i].indent != 0 {
        return None;
    }
    map.insert(canon, rows[i].line);
    canon += 1;
    while i < rows.len() {
        if rows[i].comment {
            if rows[i].indent != 0 {
                return None;
            }
            map.insert(canon, rows[i].line);
            canon += 1;
            i += 1;
            continue;
        }
        if rows[i].indent != 0 {
            return None;
        }
        let stem = stem_of(&rows[i].text);
        match stem {
            "Say" | "Remember" => {
                let line = rows[i].line;
                i += 1;
                if i < rows.len() && !rows[i].comment && rows[i].indent > 0 {
                    return None;
                }
                map.insert(canon, line);
                canon += 1;
            }
            "From" => {
                let header = rows[i].line;
                i += 1;
                let mut steps = Vec::new();
                while i < rows.len() && rows[i].indent > 0 {
                    if rows[i].comment {
                        return None;
                    }
                    let step = stem_of(&rows[i].text);
                    let call = match step {
                        "Call" => true,
                        "Count" | "Keep" | "Order" | "Write" | "Number" => false,
                        _ => return None,
                    };
                    steps.push((call, rows[i].line));
                    i += 1;
                }
                let segments = 1 + steps.iter().filter(|(call, _)| !call).count();
                if segments <= 2 {
                    let line = steps
                        .iter()
                        .find(|(call, _)| !call)
                        .map(|(_, line)| *line)
                        .unwrap_or(header);
                    map.insert(canon, line);
                    canon += 1;
                } else {
                    map.insert(canon, header);
                    canon += 1;
                    for (call, line) in steps {
                        if !call {
                            map.insert(canon, line);
                            canon += 1;
                        }
                    }
                }
            }
            _ => return None,
        }
    }
    Some(map)
}

struct Row {
    line: u32,
    indent: usize,
    text: String,
    comment: bool,
}

fn rows(src: &str) -> Vec<Row> {
    let mut out = Vec::new();
    for (idx, raw) in src.lines().enumerate() {
        let line = (idx + 1) as u32;
        let indent = raw.len() - raw.trim_start_matches(' ').len();
        let text = raw.trim().to_string();
        if text.is_empty() {
            continue;
        }
        out.push(Row {
            line,
            indent,
            comment: text.starts_with("--"),
            text,
        });
    }
    out
}

fn is_controlled(src: &str) -> bool {
    for line in src.lines() {
        let text = line.trim();
        if text.is_empty() || text.starts_with("--") {
            continue;
        }
        let word = text
            .split(|c: char| !c.is_ascii_alphanumeric())
            .next()
            .unwrap_or("");
        return word.chars().next().is_some_and(|c| c.is_ascii_uppercase());
    }
    false
}

fn stem_of(text: &str) -> &str {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .next()
        .unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn example(rel: &str) -> String {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(rel);
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn hello_print_lands_on_the_say_line() {
        let src = example("examples/01-hello/main.jb");
        assert_eq!(debug_source_line(&src, 1), 1);
        assert_eq!(debug_source_line(&src, 2), 2);
        assert_eq!(debug_source_line(&src, 3), 2);
    }

    #[test]
    fn words_statements_land_on_the_jb_lines() {
        let src = example("examples/06-words/main.jb");
        assert_eq!(debug_source_line(&src, 3), 2, "Remember");
        assert_eq!(debug_source_line(&src, 4), 4, "Count");
        assert_eq!(debug_source_line(&src, 5), 5, "From the entries");
        assert_eq!(debug_source_line(&src, 9), 10, "first Say");
        assert_eq!(debug_source_line(&src, 10), 11, "second Say");
    }

    #[test]
    fn canonical_programs_keep_their_span_lines() {
        let src = "to main\n  print(\"hello, world\")\n";
        assert_eq!(debug_source_line(src, 2), 2);
        assert_eq!(debug_source_line(src, 3), 3);
    }
}
