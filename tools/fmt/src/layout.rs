//! Canonical layout.
//! v0.2 files that parse go through `jb-check`'s printer, so lowercase source
//! is reprinted and not rewritten into sentences. v0.3 files get 2-space
//! blocks, one space between tokens, and collapsed blank lines.

use crate::analyze::is_sentence_doc;
use crate::lex::{self, opens_block, Line};

#[derive(Debug)]
pub struct FmtError {
    pub message: String,
    pub line: usize,
    pub code: String,
}

pub fn format_source(src: &str) -> Result<String, FmtError> {
    let src = src.replace('\r', "");
    match lex::split(&src) {
        Ok(lines) if is_sentence_doc(&lines) => Ok(format_lines(&lines)),
        Ok(_) => format_v2(&src),
        Err(e) => {
            let v2 = format_v2(&src);
            if v2.is_ok() {
                return v2;
            }
            Err(FmtError {
                message: e.message,
                line: e.line as usize + 1,
                code: "JB0001".into(),
            })
        }
    }
}

fn format_v2(src: &str) -> Result<String, FmtError> {
    match jb_check::parse(src) {
        Ok(tree) => Ok(jb_check::print::render(&tree)),
        Err(e) => Err(FmtError {
            message: e.msg,
            line: e.line,
            code: e.code,
        }),
    }
}

fn format_lines(lines: &[Line]) -> String {
    let depths = depths(lines);
    let mut kept: Vec<(i32, String, bool)> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.blank {
            if keep_blank(lines, &depths, i) {
                kept.push((depths[i], String::new(), false));
            }
            continue;
        }
        let mut text = "  ".repeat(depths[i].max(0) as usize);
        let code = lex::join_tokens(&line.tokens);
        text.push_str(&code);
        if let Some(note) = &line.comment {
            if !code.is_empty() {
                text.push(' ');
            }
            text.push_str("--");
            if !note.is_empty() {
                text.push(' ');
                text.push_str(note);
            }
        }
        kept.push((depths[i], text, opens_block(line)));
    }
    let mut collapsed = Vec::new();
    for item in kept {
        if item.1.is_empty()
            && collapsed
                .last()
                .is_some_and(|prev: &(i32, String, bool)| prev.1.is_empty())
        {
            continue;
        }
        collapsed.push(item);
    }
    while collapsed.first().is_some_and(|item| item.1.is_empty()) {
        collapsed.remove(0);
    }
    while collapsed.last().is_some_and(|item| item.1.is_empty()) {
        collapsed.pop();
    }
    let mut out = String::new();
    for (_, text, _) in collapsed {
        out.push_str(&text);
        out.push('\n');
    }
    if out.is_empty() {
        out.push('\n');
    }
    out
}

fn depths(lines: &[Line]) -> Vec<i32> {
    let mut depths = vec![0; lines.len()];
    let mut stack = vec![0usize];
    for (idx, line) in lines.iter().enumerate() {
        if line.blank {
            depths[idx] = stack.len() as i32 - 1;
            continue;
        }
        let ind = line.indent;
        while stack.len() > 1 && ind < *stack.last().unwrap() {
            stack.pop();
        }
        if ind > *stack.last().unwrap() {
            stack.push(ind);
        }
        depths[idx] = stack.len() as i32 - 1;
    }
    depths
}

fn keep_blank(lines: &[Line], depths: &[i32], i: usize) -> bool {
    let prev = (0..i).rev().find(|j| !lines[*j].blank);
    let next = (i + 1..lines.len()).find(|j| !lines[*j].blank);
    let (Some(prev), Some(next)) = (prev, next) else {
        return false;
    };
    if opens_block(&lines[prev]) {
        return false;
    }
    if depths[next] < depths[prev] && depths[next] != 0 {
        return false;
    }
    true
}
