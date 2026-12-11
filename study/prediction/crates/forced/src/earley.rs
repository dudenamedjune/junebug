use std::collections::HashSet;

use crate::gbnf::{parse_gbnf, Grammar};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct Item {
    rule: u16,
    dot: u16,
    origin: u16,
}

#[derive(Clone, Debug)]
pub struct Allow {
    pub terms: Vec<String>,
    pub eof: bool,
}

impl Allow {
    pub fn n_options(&self) -> usize {
        self.terms.len() + usize::from(self.eof)
    }

    pub fn is_forced_token(&self, token: &str) -> bool {
        !self.eof && self.terms.len() == 1 && self.terms[0] == token
    }
}

#[derive(Clone, Debug)]
pub struct Position {
    pub token: String,
    pub n_options: usize,
    pub options: Vec<String>,
    pub eof: bool,
    pub forced: bool,
}

#[derive(Clone, Debug)]
pub struct Analysis {
    pub parsed: bool,
    pub tokens: usize,
    pub forced: usize,
    pub fraction: f64,
    pub positions: Vec<Position>,
}

#[derive(Clone)]
pub struct Chart {
    grammar: Grammar,
    sets: Vec<Vec<Item>>,
}

impl Chart {
    pub fn parse(grammar: Grammar, tokens: &[String]) -> Result<Self, String> {
        let mut chart = Chart {
            grammar,
            sets: vec![Vec::new(); tokens.len() + 1],
        };
        let start_rules = chart
            .grammar
            .by
            .get(&chart.grammar.start)
            .cloned()
            .ok_or("start symbol has no rules")?;
        let mut seen = vec![HashSet::new(); tokens.len() + 1];
        for rule in start_rules {
            chart.add(0, Item { rule: rule as u16, dot: 0, origin: 0 }, &mut seen);
        }
        let n = tokens.len();
        for i in 0..=n {
            let mut pos = 0;
            while pos < chart.sets[i].len() {
                let item = chart.sets[i][pos];
                let rhs_len = chart.grammar.rules[item.rule as usize].1.len();
                if item.dot as usize == rhs_len {
                    let lhs = chart.grammar.rules[item.rule as usize].0.clone();
                    let origin = item.origin as usize;
                    let mut parent = 0;
                    while parent < chart.sets[origin].len() {
                        let p = chart.sets[origin][parent];
                        let prhs = &chart.grammar.rules[p.rule as usize].1;
                        if (p.dot as usize) < prhs.len() && prhs[p.dot as usize] == lhs {
                            chart.add(
                                i,
                                Item {
                                    rule: p.rule,
                                    dot: p.dot + 1,
                                    origin: p.origin,
                                },
                                &mut seen,
                            );
                        }
                        parent += 1;
                    }
                } else {
                    let sym = chart.grammar.rules[item.rule as usize].1[item.dot as usize].clone();
                    if chart.grammar.nonterm.contains(&sym) {
                        if let Some(alts) = chart.grammar.by.get(&sym).cloned() {
                            for alt in alts {
                                chart.add(
                                    i,
                                    Item {
                                        rule: alt as u16,
                                        dot: 0,
                                        origin: i as u16,
                                    },
                                    &mut seen,
                                );
                            }
                        }
                    } else if i < n && tokens[i] == sym {
                        chart.add(
                            i + 1,
                            Item {
                                rule: item.rule,
                                dot: item.dot + 1,
                                origin: item.origin,
                            },
                            &mut seen,
                        );
                    }
                }
                pos += 1;
            }
        }
        for (i, token) in tokens.iter().enumerate() {
            let allow = chart.allow_at(i);
            if !allow.terms.iter().any(|t| t == token) {
                return Err(format!(
                    "token {i} {token} not in {{{}}}",
                    allow.terms.join(", ")
                ));
            }
        }
        Ok(chart)
    }

    fn add(&mut self, i: usize, item: Item, seen: &mut [HashSet<Item>]) {
        if seen[i].insert(item) {
            self.sets[i].push(item);
        }
    }

    pub fn allow_end(&self) -> Allow {
        self.allow_at(self.sets.len() - 1)
    }

    pub fn allow_at(&self, i: usize) -> Allow {
        let mut terms = Vec::new();
        let mut have = HashSet::new();
        for item in &self.sets[i] {
            let rhs = &self.grammar.rules[item.rule as usize].1;
            if (item.dot as usize) < rhs.len() {
                let sym = &rhs[item.dot as usize];
                if !self.grammar.nonterm.contains(sym) && have.insert(sym.clone()) {
                    terms.push(sym.clone());
                }
            }
        }
        terms.sort();
        Allow {
            eof: self.accepted_at(i),
            terms,
        }
    }

    pub fn accepted_at(&self, i: usize) -> bool {
        self.sets[i].iter().any(|item| {
            item.origin == 0
                && self.grammar.rules[item.rule as usize].0 == self.grammar.start
                && item.dot as usize == self.grammar.rules[item.rule as usize].1.len()
        })
    }

    pub fn step(&self, token: &str) -> Result<Chart, String> {
        let i = self.sets.len() - 1;
        let allow = self.allow_at(i);
        if !allow.terms.iter().any(|t| t == token) {
            return Err(format!("cannot step {token}"));
        }
        let mut next = self.clone();
        next.sets.push(Vec::new());
        let mut seen: Vec<HashSet<Item>> = next.sets.iter().map(|set| set.iter().copied().collect()).collect();
        // Scan from the previous last set, then close the new set.
        let origin_set = i;
        for item in self.sets[origin_set].clone() {
            let rhs = &next.grammar.rules[item.rule as usize].1;
            if (item.dot as usize) < rhs.len() {
                let sym = &rhs[item.dot as usize];
                if !next.grammar.nonterm.contains(sym) && sym == token {
                    let added = Item {
                        rule: item.rule,
                        dot: item.dot + 1,
                        origin: item.origin,
                    };
                    if seen[origin_set + 1].insert(added) {
                        next.sets[origin_set + 1].push(added);
                    }
                }
            }
        }
        let j = origin_set + 1;
        let mut pos = 0;
        while pos < next.sets[j].len() {
            let item = next.sets[j][pos];
            let rhs_len = next.grammar.rules[item.rule as usize].1.len();
            if item.dot as usize == rhs_len {
                let lhs = next.grammar.rules[item.rule as usize].0.clone();
                let origin = item.origin as usize;
                let mut parent = 0;
                while parent < next.sets[origin].len() {
                    let p = next.sets[origin][parent];
                    let prhs = &next.grammar.rules[p.rule as usize].1;
                    if (p.dot as usize) < prhs.len() && prhs[p.dot as usize] == lhs {
                        let added = Item {
                            rule: p.rule,
                            dot: p.dot + 1,
                            origin: p.origin,
                        };
                        if seen[j].insert(added) {
                            next.sets[j].push(added);
                        }
                    }
                    parent += 1;
                }
            } else {
                let sym = next.grammar.rules[item.rule as usize].1[item.dot as usize].clone();
                if next.grammar.nonterm.contains(&sym) {
                    if let Some(alts) = next.grammar.by.get(&sym).cloned() {
                        for alt in alts {
                            let added = Item {
                                rule: alt as u16,
                                dot: 0,
                                origin: j as u16,
                            };
                            if seen[j].insert(added) {
                                next.sets[j].push(added);
                            }
                        }
                    }
                }
            }
            pos += 1;
        }
        Ok(next)
    }
}

pub fn analyze(grammar: &Grammar, tokens: &[String]) -> Result<Analysis, String> {
    let chart = Chart::parse(grammar.clone(), tokens)?;
    let mut positions = Vec::new();
    let mut forced = 0;
    for (i, token) in tokens.iter().enumerate() {
        let allow = chart.allow_at(i);
        let is_forced = allow.is_forced_token(token);
        if is_forced {
            forced += 1;
        }
        let mut options = allow.terms.clone();
        if allow.eof {
            options.push("EOF".to_string());
        }
        positions.push(Position {
            token: token.clone(),
            n_options: allow.n_options(),
            options,
            eof: allow.eof,
            forced: is_forced,
        });
    }
    let tokens_n = tokens.len();
    Ok(Analysis {
        parsed: chart.accepted_at(tokens_n),
        tokens: tokens_n,
        forced,
        fraction: if tokens_n == 0 {
            0.0
        } else {
            forced as f64 / tokens_n as f64
        },
        positions,
    })
}

pub fn load_and_analyze(gbnf: &str, tokens: &[String]) -> Result<Analysis, String> {
    let grammar = parse_gbnf(gbnf)?;
    analyze(&grammar, tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sequence_is_forced() {
        let g = parse_gbnf("root ::= A B C\n").unwrap();
        let a = analyze(&g, &["A".into(), "B".into(), "C".into()]).unwrap();
        assert!(a.parsed);
        assert_eq!(a.forced, 3);
    }

    #[test]
    fn a_choice_is_not_forced() {
        let g = parse_gbnf("root ::= a\na ::= A X | A Y\n").unwrap();
        let a = analyze(&g, &["A".into(), "X".into()]).unwrap();
        assert!(a.positions[0].forced);
        assert!(!a.positions[1].forced);
        assert_eq!(a.positions[1].n_options, 2);
    }

    #[test]
    fn eof_is_an_option_after_a_finished_alternative() {
        let g = parse_gbnf("root ::= a\na ::= A | A B\n").unwrap();
        let a = analyze(&g, &["A".into(), "B".into()]).unwrap();
        assert!(a.positions[0].forced);
        assert!(a.positions[1].eof);
        assert!(!a.positions[1].forced);
    }
}
