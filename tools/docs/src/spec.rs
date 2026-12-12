//! Pull the normative tables out of SPEC.md. The prose stays in the spec.
//! These structs are the index the pages are built from.

#[derive(Clone, Debug)]
pub struct Spec {
    pub text: String,
    pub nodes: Vec<NodeKind>,
    pub errors: Vec<ErrorCode>,
    pub foreign: Vec<Foreign>,
    pub decisions: Vec<Row>,
    pub questions: Vec<Row>,
}

#[derive(Clone, Debug)]
pub struct NodeKind {
    pub name: String,
    pub fields: String,
    pub from: String,
    pub group: String,
}

#[derive(Clone, Debug)]
pub struct ErrorCode {
    pub code: String,
    pub area: String,
    pub summary: String,
}

#[derive(Clone, Debug)]
pub struct Foreign {
    pub written: Vec<String>,
    pub code: String,
    pub answer: String,
    pub fix: String,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub id: String,
    pub left: String,
    pub right: String,
}

impl Spec {
    pub fn subsection<'a>(&'a self, id: &str) -> Option<&'a str> {
        let marker = format!("§{id}");
        let bytes = self.text.as_str();
        let mut search = 0;
        while let Some(rel) = bytes[search..].find(&marker) {
            let at = search + rel;
            let after = at + marker.len();
            let boundary = after == bytes.len()
                || bytes[after..].starts_with(|c: char| {
                    c.is_whitespace() || c == '.' || c == '*' || c == '`' || c == ':' || c == ')'
                });
            // Reject §8 matching inside §8.1 when the id is exactly a shorter prefix.
            let prev_ok =
                at == 0 || !bytes[..at].ends_with(|c: char| c.is_ascii_digit() || c == '.');
            if boundary && prev_ok {
                let rest = &bytes[at..];
                let end = rest[marker.len()..]
                    .find("\n§")
                    .map(|i| marker.len() + i)
                    .unwrap_or(rest.len());
                // Also stop at a markdown heading.
                let end = rest[..end].find("\n## ").unwrap_or(end);
                return Some(&rest[..end]);
            }
            search = after;
        }
        None
    }

    pub fn decision(&self, id: &str) -> Option<&Row> {
        self.decisions.iter().find(|r| r.id == id)
    }

    pub fn question(&self, id: &str) -> Option<&Row> {
        self.questions.iter().find(|r| r.id == id)
    }
}

pub fn load(text: &str) -> Result<Spec, String> {
    let nodes = parse_nodes(text)?;
    let errors = parse_errors(text)?;
    let foreign = parse_foreign(text)?;
    let decisions = parse_rows(text, "d")?;
    let questions = parse_rows(text, "q")?;
    if !decisions.iter().any(|r| r.id == "d1") {
        return Err("missing decision d1".into());
    }
    if !questions.iter().any(|r| r.id == "q14") {
        return Err("missing question q14".into());
    }
    Ok(Spec {
        text: text.to_string(),
        nodes,
        errors,
        foreign,
        decisions,
        questions,
    })
}

fn parse_nodes(text: &str) -> Result<Vec<NodeKind>, String> {
    let section = slice_heading(text, "## §6 ", "## §7 ")?;
    let mut nodes = Vec::new();
    let mut group = "declarations".to_string();
    for line in section.lines() {
        let trim = line.trim();
        if trim.starts_with("statements:") {
            group = "statements".into();
        }
        if let Some(node) = table_node(trim, &group) {
            if !nodes.iter().any(|n: &NodeKind| n.name == node.name) {
                nodes.push(node);
            }
        }
    }
    let expr = section
        .lines()
        .find(|l| l.trim_start().starts_with("expressions:"))
        .ok_or("§6 has no expression list")?;
    push_kinds(&mut nodes, expr, "expressions");
    if let Some(line) = section
        .lines()
        .find(|l| l.trim_start().starts_with("patterns:"))
    {
        push_kinds(&mut nodes, line, "patterns");
    }
    if let Some(line) = section
        .lines()
        .find(|l| l.trim_start().starts_with("types:"))
    {
        push_kinds(&mut nodes, line, "types");
    }
    if nodes.iter().any(|n| n.name == "module") && nodes.iter().any(|n| n.name == "bin") {
        Ok(nodes)
    } else {
        Err(format!(
            "node list looks incomplete: {}",
            nodes
                .iter()
                .map(|n| n.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }
}

fn table_node(line: &str, group: &str) -> Option<NodeKind> {
    if !line.starts_with('|') {
        return None;
    }
    let cells = split_row(line);
    if cells.len() < 2 {
        return None;
    }
    let name = cells[0].trim().trim_matches('`').to_string();
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase()) || name == "k" {
        return None;
    }
    let fields = cells[1].trim().to_string();
    let from = cells
        .get(2)
        .map(|s| s.trim().trim_matches('`').to_string())
        .filter(|s| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ',' || c == ' ')
        })
        .unwrap_or_default();
    Some(NodeKind {
        name,
        fields,
        from,
        group: group.to_string(),
    })
}

fn push_kinds(nodes: &mut Vec<NodeKind>, line: &str, group: &str) {
    for (raw, _) in tick_groups(line) {
        let name = raw.split_whitespace().next().unwrap_or("").trim();
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase()) {
            continue;
        }
        // `orelse or and ...` is the op list, not a kind. A kind is one word,
        // optionally followed by a field block.
        let kind = if raw.contains('{') || !raw.contains(' ') {
            name.to_string()
        } else {
            continue;
        };
        if nodes.iter().any(|n| n.name == kind) {
            continue;
        }
        let fields = raw
            .find('{')
            .map(|i| raw[i..].trim().to_string())
            .unwrap_or_default();
        nodes.push(NodeKind {
            name: kind,
            fields,
            from: String::new(),
            group: group.to_string(),
        });
    }
}

fn tick_groups(line: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            if let Some(rel) = line[i + 1..].find('`') {
                out.push((line[i + 1..i + 1 + rel].to_string(), i));
                i += rel + 2;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn parse_errors(text: &str) -> Result<Vec<ErrorCode>, String> {
    let section = slice_heading(text, "## §11 ", "## §12 ")?;
    let mut errors = Vec::new();
    for line in section.lines() {
        let trim = line.trim();
        if !trim.starts_with("| JB") {
            continue;
        }
        let cells = split_row(trim);
        if cells.len() < 3 {
            continue;
        }
        let area = cells[1].trim().to_string();
        let body = &cells[2];
        let found = code_spans(body);
        for (code, summary) in found {
            if errors.iter().any(|e: &ErrorCode| e.code == code) {
                continue;
            }
            errors.push(ErrorCode {
                code,
                area: area.clone(),
                summary,
            });
        }
    }
    errors.sort_by(|a, b| a.code.cmp(&b.code));
    if errors.len() < 40 {
        return Err(format!("only {} JB codes in §11.5", errors.len()));
    }
    Ok(errors)
}

fn code_spans(body: &str) -> Vec<(String, String)> {
    let mut starts = Vec::new();
    let mut i = 0;
    let b = body.as_bytes();
    while i + 6 <= b.len() {
        if b[i] == b'J' && b[i + 1] == b'B' && b[i + 2..i + 6].iter().all(|c| c.is_ascii_digit()) {
            starts.push(i);
            i += 6;
        } else {
            i += 1;
        }
    }
    let mut out = Vec::new();
    for (n, start) in starts.iter().enumerate() {
        let code = body[*start..*start + 6].to_string();
        let from = *start + 6;
        let to = starts.get(n + 1).copied().unwrap_or(body.len());
        let summary = body[from..to].trim().trim_matches('.').trim().to_string();
        out.push((code, summary));
    }
    out
}

fn parse_foreign(text: &str) -> Result<Vec<Foreign>, String> {
    let section = slice_heading(text, "## §7 ", "## §8 ")?;
    let mut rows = Vec::new();
    let mut in_table = false;
    for line in section.lines() {
        let trim = line.trim();
        if trim.starts_with("| written") {
            in_table = true;
            continue;
        }
        if !in_table {
            continue;
        }
        if !trim.starts_with('|') {
            break;
        }
        if trim.contains("---") {
            continue;
        }
        let cells = split_row(trim);
        if cells.len() < 4 {
            continue;
        }
        let written = tick_groups(&cells[0])
            .into_iter()
            .map(|(s, _)| unescape_pipes(&s))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        // Rows like `x be …` have no backtick pair that is only the habit.
        let written = if written.is_empty() {
            vec![cells[0].trim().to_string()]
        } else {
            written
        };
        rows.push(Foreign {
            written,
            code: cells[1].trim().to_string(),
            answer: cells[2].trim().to_string(),
            fix: cells[3].trim().to_string(),
        });
    }
    if rows.is_empty() {
        return Err("no §7.4 rows".into());
    }
    Ok(rows)
}

fn parse_rows(text: &str, prefix: &str) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for line in text.lines() {
        let trim = line.trim();
        if !trim.starts_with('|') {
            continue;
        }
        let cells = split_row(trim);
        if cells.len() < 3 {
            continue;
        }
        let id = cells[0].trim().to_string();
        if !id.starts_with(prefix) || !id[prefix.len()..].chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        rows.push(Row {
            id,
            left: cells[1].trim().to_string(),
            right: cells[2].trim().to_string(),
        });
    }
    Ok(rows)
}

fn slice_heading<'a>(text: &'a str, start: &str, end: &str) -> Result<&'a str, String> {
    let from = text.find(start).ok_or_else(|| format!("missing {start}"))?;
    let rest = &text[from..];
    let to = rest.find(end).ok_or_else(|| format!("missing {end}"))?;
    Ok(&rest[..to])
}

/// Split a markdown table row on unescaped pipes.
fn split_row(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'|') {
            cur.push('|');
            chars.next();
        } else if c == '|' {
            cells.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    if !cur.trim().is_empty() {
        cells.push(cur.trim().to_string());
    }
    cells.into_iter().filter(|c| !c.is_empty()).collect()
}

fn unescape_pipes(s: &str) -> String {
    s.replace("\\|", "|")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn spec() -> Spec {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let text = fs::read_to_string(root.join("SPEC.md")).unwrap();
        load(&text).unwrap()
    }

    #[test]
    fn indexes_the_normative_tables() {
        let s = spec();
        let names: Vec<_> = s.nodes.iter().map(|n| n.name.as_str()).collect();
        for kind in [
            "module", "let", "fn", "guard", "for", "match", "arm", "bin", "pwild", "tname",
            "lambda", "do",
        ] {
            assert!(names.contains(&kind), "missing {kind} in {names:?}");
        }
        let let_node = s.nodes.iter().find(|n| n.name == "let").unwrap();
        assert_eq!(let_node.from, "let_decl");
        assert_eq!(
            s.errors.len(),
            46,
            "{:?}",
            s.errors.iter().map(|e| &e.code).collect::<Vec<_>>()
        );
        assert!(s.errors.iter().any(|e| e.code == "JB0001"));
        assert!(s.errors.iter().any(|e| e.code == "JB0004"));
        assert!(s.errors.iter().any(|e| e.code == "JB2020"));
        assert!(s.errors.iter().any(|e| e.code == "JB2021"));
        assert!(s.errors.iter().any(|e| e.code == "JB4006"));
        assert!(s.errors.iter().any(|e| e.code == "JB4101"));
        assert!(s.errors.iter().any(|e| e.code == "JB5003"));
        assert!(s.errors.iter().any(|e| e.code == "JB3103"));
        assert!(s
            .foreign
            .iter()
            .any(|f| f.written.iter().any(|w| w == "||")));
        assert!(s.decision("d1").is_some());
        assert!(s.decision("d3").is_some());
        assert!(s.subsection("9.2").is_some());
        assert!(s.subsection("8.1").is_some());
        assert!(s.subsection("14.8").is_some());
    }
}
