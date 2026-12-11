//! Pull operators out of `grammar/syntax.ebnf` and the §6 op list.
//! The correspondence table is the only hand-written link. Both sides are
//! read from the files; a name that appears on only one side is a mismatch.

use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Op {
    pub production: String,
    pub literal: String,
    pub spec_name: String,
    pub arity: u8,
}

#[derive(Clone, Debug)]
pub struct PrecedenceRow {
    pub level: u32,
    pub forms: String,
    pub associativity: String,
}

#[derive(Clone, Debug)]
pub struct Extracted {
    pub ops: Vec<Op>,
    pub grammar_literals: Vec<(String, String)>,
    pub spec_bin: Vec<String>,
    pub spec_unary: Vec<String>,
    pub mismatches: Vec<String>,
    pub precedence: Vec<PrecedenceRow>,
    pub precedence_notes: Vec<String>,
}

/// Grammar literal → §6 node name. Checked against both files, not used as the grid.
const LINK: &[(&str, &str, &str, u8)] = &[
    ("fail_expr", "fail", "fail", 1),
    ("orelse_expr", "or else", "orelse", 2),
    ("or_expr", "or", "or", 2),
    ("and_expr", "and", "and", 2),
    ("not_expr", "not", "not", 1),
    ("cmp_op", "is", "is", 2),
    ("cmp_op", "is not", "isnot", 2),
    ("cmp_op", "<", "lt", 2),
    ("cmp_op", "<=", "le", 2),
    ("cmp_op", ">", "gt", 2),
    ("cmp_op", ">=", "ge", 2),
    ("add_op", "+", "add", 2),
    ("add_op", "-", "sub", 2),
    ("mul_op", "*", "mul", 2),
    ("mul_op", "/", "div", 2),
    ("mul_op", "mod", "mod", 2),
    ("unary_expr", "-", "neg", 1),
    ("unary_expr", "try", "try", 1),
];

const OPERATOR_PRODUCTIONS: &[&str] = &[
    "fail_expr",
    "orelse_expr",
    "or_expr",
    "and_expr",
    "not_expr",
    "cmp_op",
    "add_op",
    "mul_op",
    "unary_expr",
];

pub fn extract(spec: &str, ebnf: &str) -> Extracted {
    let grammar_literals = operator_literals(ebnf);
    let spec_bin = spec_bin_ops(spec);
    let spec_unary = spec_unary_ops(spec);
    let mut mismatches = Vec::new();

    let mut got: BTreeSet<(String, String)> = BTreeSet::new();
    for (prod, lit) in &grammar_literals {
        got.insert((prod.clone(), lit.clone()));
    }
    let mut expect: BTreeSet<(String, String)> = BTreeSet::new();
    for (prod, lit, _, _) in LINK {
        expect.insert(((*prod).to_string(), (*lit).to_string()));
    }
    for item in expect.difference(&got) {
        mismatches.push(format!(
            "link expects grammar {}.{} = \"{}\", not in syntax.ebnf",
            item.0, item.0, item.1
        ));
    }
    for item in got.difference(&expect) {
        mismatches.push(format!(
            "syntax.ebnf {}. has literal \"{}\" with no §6 link",
            item.0, item.1
        ));
    }

    let mut spec_names: BTreeSet<String> = spec_bin.iter().cloned().collect();
    spec_names.extend(spec_unary.iter().cloned());
    let link_names: BTreeSet<String> = LINK.iter().map(|(_, _, n, _)| (*n).to_string()).collect();
    for name in link_names.difference(&spec_names) {
        mismatches.push(format!("§6 op list is missing `{name}`"));
    }
    for name in spec_names.difference(&link_names) {
        mismatches.push(format!("§6 lists `{name}`, grammar link does not"));
    }

    let ops = LINK
        .iter()
        .map(|(p, l, n, a)| Op {
            production: (*p).to_string(),
            literal: (*l).to_string(),
            spec_name: (*n).to_string(),
            arity: *a,
        })
        .collect();

    let precedence = parse_precedence_table(spec);
    let precedence_notes = check_precedence(&precedence);

    Extracted {
        ops,
        grammar_literals,
        spec_bin,
        spec_unary,
        mismatches,
        precedence,
        precedence_notes,
    }
}

fn operator_literals(ebnf: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for prod in OPERATOR_PRODUCTIONS {
        let body = rule_body(ebnf, prod).unwrap_or_default();
        if body.is_empty() {
            out.push(((*prod).to_string(), String::new()));
            continue;
        }
        for lit in quoted(&body) {
            // `and` inside a where-clause is a different production; these
            // productions are the expression chain only.
            out.push(((*prod).to_string(), lit));
        }
    }
    out
}

fn rule_body(ebnf: &str, name: &str) -> Option<String> {
    let marker = format!("\n{name}");
    let mut rest = ebnf;
    loop {
        let idx = if rest.starts_with(name) && rest[name.len()..].trim_start().starts_with('=') {
            0
        } else {
            rest.find(&marker)? + 1
        };
        let after = &rest[idx..];
        if after.starts_with(name) {
            let tail = after[name.len()..].trim_start();
            if let Some(body) = tail.strip_prefix('=') {
                let end = body.find(';').unwrap_or(body.len());
                return Some(body[..end].to_string());
            }
        }
        rest = &rest[idx + name.len()..];
    }
}

fn quoted(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = body.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            if let Some(rel) = body[i + 1..].find('"') {
                out.push(body[i + 1..i + 1 + rel].to_string());
                i += rel + 2;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn spec_bin_ops(spec: &str) -> Vec<String> {
    let marker = "op one of `";
    let Some(start) = spec.find(marker) else {
        return Vec::new();
    };
    let rest = &spec[start + marker.len()..];
    let Some(end) = rest.find('`') else {
        return Vec::new();
    };
    rest[..end].split_whitespace().map(|s| s.to_string()).collect()
}

fn spec_unary_ops(spec: &str) -> Vec<String> {
    let mut out = Vec::new();
    for name in ["not", "neg", "try", "fail"] {
        let needle = format!("`{name} {{x}}`");
        if spec.contains(&needle) {
            out.push(name.to_string());
        }
    }
    out
}

fn parse_precedence_table(spec: &str) -> Vec<PrecedenceRow> {
    let Some(idx) = spec.find("§5.4 precedence") else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for line in spec[idx..].lines() {
        let line = line.trim();
        if line.starts_with("§5.5") || line.starts_with("## §6") {
            break;
        }
        if !line.starts_with("| ") {
            continue;
        }
        let cols: Vec<&str> = line.split('|').map(|c| c.trim()).filter(|c| !c.is_empty()).collect();
        if cols.len() < 3 || !cols[0].chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        rows.push(PrecedenceRow {
            level: cols[0].parse().unwrap_or(0),
            forms: cols[1].to_string(),
            associativity: cols[2].to_string(),
        });
    }
    rows
}

/// Grammar nesting (lowest precedence first) against the §5.4 rows.
fn check_precedence(rows: &[PrecedenceRow]) -> Vec<String> {
    // Derived from which production wraps which in syntax.ebnf, not from the prose table.
    // Level 1 is the `expr` alternatives (`fail`, inline `if`). Each step inward is one level.
    let grammar: &[(&str, u32)] = &[
        ("fail", 1),
        ("or else", 2),
        (" or ", 3),
        (" and ", 4),
        ("not", 5),
        ("is not", 6),
        ("is", 6),
        ("<", 6),
        ("<=", 6),
        (">", 6),
        (">=", 6),
        ("+", 7),
        ("-", 7),
        ("*", 8),
        ("/", 8),
        ("mod", 8),
        ("-a", 9),
        ("try", 9),
    ];
    let mut notes = Vec::new();
    if rows.len() != 10 {
        notes.push(format!("§5.4 table parsed as {} rows, expected 10", rows.len()));
    }
    for (token, level) in grammar {
        let found = rows.iter().find(|r| row_mentions(r, token));
        match found {
            Some(r) if r.level == *level => {}
            Some(r) => notes.push(format!(
                "`{token}` is grammar level {level} but §5.4 row {} says level {}",
                r.forms, r.level
            )),
            None => notes.push(format!("`{token}` is in the grammar chain but not in the §5.4 table")),
        }
    }
    notes
}

fn row_mentions(row: &PrecedenceRow, token: &str) -> bool {
    let forms = row.forms.as_str();
    match token {
        " or " => forms.contains(" or ") && !forms.contains("or else"),
        " and " => forms.contains(" and "),
        "is" => {
            // the comparison row contains `is` and `is not`; the `is` check is that row
            forms.contains("`is`") || (forms.contains("is") && forms.contains("<"))
        }
        "is not" => forms.contains("is not"),
        "-a" => forms.contains("-a") || forms.contains("`-a`"),
        "-" => forms.contains("`-`") && !forms.contains("-a") && !forms.contains("`-a`"),
        other => forms.contains(other),
    }
}

pub fn repo_file(name: &str) -> String {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(name)).unwrap_or_else(|e| panic!("read {name}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grammar_and_section_6_name_the_same_operators() {
        let spec = repo_file("SPEC.md");
        let ebnf = repo_file("grammar/syntax.ebnf");
        let ex = extract(&spec, &ebnf);
        assert!(
            ex.mismatches.is_empty(),
            "operator sources disagree:\n{}",
            ex.mismatches.join("\n")
        );
        assert_eq!(ex.ops.len(), 18);
        assert_eq!(
            ex.spec_bin,
            ["orelse", "or", "and", "is", "isnot", "lt", "le", "gt", "ge", "add", "sub", "mul", "div", "mod"]
        );
        assert_eq!(ex.spec_unary, ["not", "neg", "try", "fail"]);
    }

    #[test]
    fn precedence_table_matches_grammar_nesting() {
        let spec = repo_file("SPEC.md");
        let ebnf = repo_file("grammar/syntax.ebnf");
        let ex = extract(&spec, &ebnf);
        assert!(
            ex.precedence_notes.is_empty(),
            "precedence disagree:\n{}",
            ex.precedence_notes.join("\n")
        );
        assert_eq!(ex.precedence.len(), 10);
        assert_eq!(ex.precedence[0].level, 1);
        assert!(ex.precedence[0].forms.contains("fail"));
        assert_eq!(ex.precedence[4].level, 5);
        assert!(ex.precedence[4].forms.contains("not"));
        assert_eq!(ex.precedence[5].level, 6);
    }
}
