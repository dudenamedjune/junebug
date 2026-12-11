use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct Grammar {
    pub start: String,
    pub rules: Vec<(String, Vec<String>)>,
    pub by: HashMap<String, Vec<usize>>,
    pub nonterm: HashSet<String>,
}

pub fn parse_gbnf(text: &str) -> Result<Grammar, String> {
    let mut rules = Vec::new();
    let mut start = None;
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let Some((lhs, rest)) = line.split_once("::=") else {
            return Err(format!("not a GBNF rule: {raw}"));
        };
        let lhs = lhs.trim().to_string();
        if start.is_none() {
            start = Some(lhs.clone());
        }
        for alt in rest.split('|') {
            let rhs: Vec<String> = alt.split_whitespace().map(|s| s.to_string()).collect();
            rules.push((lhs.clone(), rhs));
        }
    }
    let start = start.ok_or("GBNF is empty")?;
    let mut by: HashMap<String, Vec<usize>> = HashMap::new();
    let mut nonterm = HashSet::new();
    for (i, (lhs, _)) in rules.iter().enumerate() {
        nonterm.insert(lhs.clone());
        by.entry(lhs.clone()).or_default().push(i);
    }
    Ok(Grammar {
        start,
        rules,
        by,
        nonterm,
    })
}
