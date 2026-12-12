//! LLVM debug metadata for `.jb` sources.
//!
//! When debug info is on, every Junebug function becomes a `DISubprogram`
//! and every instruction emitted for an IR op carries a `DILocation`. The
//! file, line, and column come from the op's span. Clang lowers that metadata
//! to a DWARF line table, so a native binary's decoded line program names the
//! `.jb` file and the source line.

use std::collections::BTreeMap;
use std::path::Path;

pub struct Dbg {
    nodes: Vec<String>,
    files: BTreeMap<String, u32>,
    locs: BTreeMap<(u32, u32, u32), u32>,
    blocks: BTreeMap<(u32, u32), u32>,
    sub_file: BTreeMap<u32, u32>,
    primary: String,
}

impl Dbg {
    pub fn new(primary: &str, optimized: bool) -> Self {
        let opt = if optimized { "true" } else { "false" };
        let (filename, directory) = split_path(primary);
        let mut nodes = Vec::new();
        nodes.push(format!(
            "distinct !DICompileUnit(language: DW_LANG_C11, file: !6, producer: \"jb-codegen\", isOptimized: {opt}, runtimeVersion: 0, emissionKind: FullDebug, splitDebugInlining: false, nameTableKind: None)"
        ));
        nodes.push(r#"!{i32 7, !"Dwarf Version", i32 5}"#.to_string());
        nodes.push(r#"!{i32 2, !"Debug Info Version", i32 3}"#.to_string());
        nodes.push("!{}".to_string());
        nodes.push("!DISubroutineType(types: !5)".to_string());
        nodes.push("!{null}".to_string());
        nodes.push(format!(
            "!DIFile(filename: {}, directory: {})",
            md_str(&filename),
            md_str(&directory)
        ));
        let mut files = BTreeMap::new();
        files.insert(primary.to_string(), 6);
        Dbg {
            nodes,
            files,
            locs: BTreeMap::new(),
            blocks: BTreeMap::new(),
            sub_file: BTreeMap::new(),
            primary: primary.to_string(),
        }
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        out.push_str("!llvm.dbg.cu = !{!0}\n");
        out.push_str("!llvm.module.flags = !{!1, !2}\n\n");
        for (i, node) in self.nodes.iter().enumerate() {
            out.push_str(&format!("!{i} = {node}\n"));
        }
        out
    }

    pub fn subprogram(&mut self, name: &str, linkage: &str, file: &str, line: u32) -> u32 {
        let file_id = self.file_id(file);
        let line = line_num(line);
        let id = self.push(format!(
            "distinct !DISubprogram(name: {}, linkageName: {}, scope: !{file_id}, file: !{file_id}, line: {line}, type: !4, scopeLine: {line}, flags: DIFlagPrototyped, spFlags: DISPFlagDefinition, unit: !0, retainedNodes: !3)",
            md_str(name),
            md_str(linkage),
        ));
        self.sub_file.insert(id, file_id);
        id
    }

    pub fn location(&mut self, sub: u32, file: &str, line: u32, col: u32) -> u32 {
        let file_id = self.file_id(file);
        let line = line_num(line);
        let col = col_num(col);
        let scope = if self.sub_file.get(&sub).copied() == Some(file_id) {
            sub
        } else {
            self.block_file(sub, file_id)
        };
        if let Some(id) = self.locs.get(&(scope, line, col)) {
            return *id;
        }
        let id = self.push(format!(
            "!DILocation(line: {line}, column: {col}, scope: !{scope})"
        ));
        self.locs.insert((scope, line, col), id);
        id
    }

    fn file_id(&mut self, path: &str) -> u32 {
        let path = if path.is_empty() {
            self.primary.clone()
        } else {
            path.to_string()
        };
        if let Some(id) = self.files.get(&path) {
            return *id;
        }
        let (filename, directory) = split_path(&path);
        let id = self.push(format!(
            "!DIFile(filename: {}, directory: {})",
            md_str(&filename),
            md_str(&directory)
        ));
        self.files.insert(path, id);
        id
    }

    fn block_file(&mut self, sub: u32, file: u32) -> u32 {
        if let Some(id) = self.blocks.get(&(sub, file)) {
            return *id;
        }
        let id = self.push(format!(
            "distinct !DILexicalBlockFile(scope: !{sub}, file: !{file}, discriminator: 0)"
        ));
        self.blocks.insert((sub, file), id);
        id
    }

    fn push(&mut self, node: String) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push(node);
        id
    }
}

pub fn md_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' | '"' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\{:02X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn split_path(path: &str) -> (String, String) {
    let p = Path::new(path);
    match p.file_name() {
        Some(name) => {
            let name = name.to_string_lossy().into_owned();
            let dir = p
                .parent()
                .map(|d| d.to_string_lossy().into_owned())
                .filter(|d| !d.is_empty())
                .unwrap_or_else(|| ".".to_string());
            (name, dir)
        }
        None => (path.to_string(), ".".to_string()),
    }
}

fn line_num(line: u32) -> u32 {
    if line == 0 {
        1
    } else {
        line
    }
}

fn col_num(col: u32) -> u32 {
    if col == 0 {
        1
    } else {
        col
    }
}

/// Attach `!dbg` to instruction lines that do not already have it.
/// Labels and blank lines stay as they are.
pub fn tag_instructions(chunk: &str, loc: u32) -> String {
    let mut out = String::new();
    for line in chunk.split_inclusive('\n') {
        let (body, nl) = match line.strip_suffix('\n') {
            Some(body) => (body, "\n"),
            None => (line, ""),
        };
        if is_instruction(body) && !body.contains("!dbg ") {
            out.push_str(body);
            out.push_str(", !dbg !");
            out.push_str(&loc.to_string());
            out.push_str(nl);
        } else {
            out.push_str(line);
        }
    }
    out
}

/// `marks` are byte offsets into `body` paired with a metadata id.
/// Text before the first mark uses `head_loc`.
pub fn apply_ranges(body: &str, marks: &[(usize, u32)], head_loc: u32) -> String {
    if marks.is_empty() {
        return tag_instructions(body, head_loc);
    }
    let mut out = tag_instructions(&body[..marks[0].0], head_loc);
    for i in 0..marks.len() {
        let start = marks[i].0;
        let end = marks.get(i + 1).map(|m| m.0).unwrap_or(body.len());
        out.push_str(&tag_instructions(&body[start..end], marks[i].1));
    }
    out
}

fn is_instruction(body: &str) -> bool {
    let trimmed = body.trim_start();
    if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.ends_with(':') {
        return false;
    }
    body.starts_with(' ') || body.starts_with('\t')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_instructions_and_skips_labels() {
        let src = "b0:\n  %t = add i32 1, 2\n  ret void\n";
        let got = tag_instructions(src, 8);
        assert!(got.contains("b0:\n"));
        assert!(got.contains("%t = add i32 1, 2, !dbg !8\n"));
        assert!(got.contains("ret void, !dbg !8\n"));
        assert!(!got.contains("b0:, !dbg"));
    }

    #[test]
    fn compile_unit_names_the_jb_file() {
        let dbg = Dbg::new("examples/01-hello/main.jb", false);
        let text = dbg.render();
        assert!(text.contains("!DICompileUnit("));
        assert!(text.contains("!DIFile(filename: \"main.jb\", directory: \"examples/01-hello\")"));
        assert!(text.contains("Debug Info Version"));
        assert!(text.contains("emissionKind: FullDebug"));
    }
}
