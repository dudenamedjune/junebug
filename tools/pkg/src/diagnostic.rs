//! Diagnostics follow SPEC §11.4: one json object per line, fields in that order.

use serde::Serialize;
use std::fmt::Write as _;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub code: String,
    pub severity: String,
    pub file: String,
    pub line: u32,
    pub end_line: u32,
    pub col: u32,
    pub message: String,
}

impl Diagnostic {
    pub fn error(file: &str, line: u32, col: u32, code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            severity: "error".to_string(),
            file: file.to_string(),
            line,
            end_line: line,
            col,
            message: message.into(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    diagnostics: Vec<Diagnostic>,
}

impl Report {
    pub fn new() -> Self {
        Self {
            diagnostics: Vec::new(),
        }
    }

    pub fn one(diagnostic: Diagnostic) -> Self {
        Self {
            diagnostics: vec![diagnostic],
        }
    }

    pub fn push(&mut self, diagnostic: Diagnostic) {
        self.diagnostics.push(diagnostic);
    }

    pub fn extend(&mut self, other: Report) {
        self.diagnostics.extend(other.diagnostics);
    }

    pub fn is_empty(&self) -> bool {
        self.diagnostics.is_empty()
    }

    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        let mut items = self.diagnostics.clone();
        items.sort_by(|a, b| {
            (&a.file, a.line, a.col, &a.code, &a.message)
                .cmp(&(&b.file, b.line, b.col, &b.code, &b.message))
        });
        items
    }

    pub fn to_json_lines(&self) -> String {
        let mut out = String::new();
        for diagnostic in self.diagnostics() {
            let line = serde_json::to_string(&diagnostic).expect("diagnostic json");
            let _ = writeln!(out, "{line}");
        }
        out
    }

    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for diagnostic in self.diagnostics() {
            let _ = writeln!(
                out,
                "{}:{}:{}: {}: {}",
                diagnostic.file,
                diagnostic.line,
                diagnostic.col,
                diagnostic.code,
                diagnostic.message
            );
        }
        out
    }

    pub fn into_result<T>(self, value: T) -> Result<T, Report> {
        if self.is_empty() {
            Ok(value)
        } else {
            Err(self)
        }
    }
}

pub fn line_col_at(src: &str, byte: usize) -> (u32, u32) {
    let byte = byte.min(src.len());
    let mut line = 1u32;
    let mut col = 1u32;
    for (index, ch) in src.char_indices() {
        if index >= byte {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

/// Column of the first occurrence of `needle`, or line 1 when it is absent.
pub fn locate(src: &str, needle: &str) -> (u32, u32) {
    match src.find(needle) {
        Some(index) => line_col_at(src, index),
        None => (1, 1),
    }
}
