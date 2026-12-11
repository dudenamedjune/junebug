//! ISO 14977 subset used by grammar/*.ebnf.
//! Terminals are quoted and do not treat backslash as an escape.
//! `"\"` is one backslash. Comments are `(* *)`.

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub name: String,
    pub expr: Expr,
    pub raw: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Seq(Vec<Expr>),
    Alt(Vec<Expr>),
    Opt(Box<Expr>),
    Rep(Box<Expr>),
    Term(String),
    Nonterm(String),
    Special(String),
}

#[derive(Clone, Debug)]
pub struct Grammar {
    pub syntax: Vec<Rule>,
    pub lexical: Vec<Rule>,
}

impl Grammar {
    pub fn rule(&self, name: &str) -> Option<&Rule> {
        self.syntax
            .iter()
            .chain(self.lexical.iter())
            .find(|r| r.name == name)
    }

    pub fn keywords(&self) -> Vec<String> {
        self.terminals_of("keyword")
    }

    pub fn phrases(&self) -> Vec<String> {
        self.terminals_of("phrase")
    }

    pub fn words(&self) -> Vec<String> {
        let mut w = self.keywords();
        w.extend(self.phrases());
        w
    }

    fn terminals_of(&self, rule: &str) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(r) = self.rule(rule) {
            terminals(&r.expr, &mut out);
        }
        out
    }

    /// Prefer a rule named for the spelling. Otherwise take the shortest rule
    /// that quotes it. `"or"` does not match the terminal `"or else"`.
    pub fn rule_for_spelling(&self, spelling: &str) -> Option<&Rule> {
        let needle = format!("\"{spelling}\"");
        let hits: Vec<&Rule> = self
            .syntax
            .iter()
            .chain(self.lexical.iter())
            .filter(|r| r.raw.contains(&needle))
            .collect();
        let stem = spelling.split(' ').next().unwrap_or(spelling);
        if let Some(rule) = hits
            .iter()
            .copied()
            .find(|r| r.name == stem || r.name.starts_with(&format!("{stem}_")))
        {
            return Some(rule);
        }
        hits.into_iter().min_by_key(|r| r.raw.len())
    }
}

fn terminals(expr: &Expr, out: &mut Vec<String>) {
    match expr {
        Expr::Term(s) => out.push(s.clone()),
        Expr::Seq(xs) | Expr::Alt(xs) => {
            for x in xs {
                terminals(x, out);
            }
        }
        Expr::Opt(x) | Expr::Rep(x) => terminals(x, out),
        _ => {}
    }
}

pub fn load(syntax_src: &str, lexical_src: &str) -> Result<Grammar, String> {
    Ok(Grammar {
        syntax: parse_grammar(syntax_src)?,
        lexical: parse_grammar(lexical_src)?,
    })
}

pub fn parse_grammar(src: &str) -> Result<Vec<Rule>, String> {
    let mut p = P { s: src, i: 0 };
    let mut rules = Vec::new();
    loop {
        p.skip()?;
        if p.eof() {
            break;
        }
        let start = p.i;
        let name = p.ident().map_err(|e| format!("{e} at byte {}", p.i))?;
        p.skip()?;
        if !p.eat('=') {
            return Err(format!("expected = after {name}"));
        }
        let expr = p.alt()?;
        p.skip()?;
        if !p.eat(';') {
            return Err(format!("expected ; after {name}"));
        }
        let raw = src[start..p.i].trim().to_string();
        rules.push(Rule { name, expr, raw });
    }
    if rules.is_empty() {
        return Err("no rules".into());
    }
    Ok(rules)
}

struct P<'a> {
    s: &'a str,
    i: usize,
}

impl<'a> P<'a> {
    fn eof(&self) -> bool {
        self.i >= self.s.len()
    }

    fn rest(&self) -> &'a str {
        &self.s[self.i..]
    }

    fn skip(&mut self) -> Result<(), String> {
        loop {
            let before = self.i;
            while let Some(c) = self.rest().chars().next() {
                if c.is_whitespace() {
                    self.i += c.len_utf8();
                } else {
                    break;
                }
            }
            if self.rest().starts_with("(*") {
                if let Some(end) = self.rest()[2..].find("*)") {
                    self.i += 2 + end + 2;
                } else {
                    return Err("unclosed ebnf comment".into());
                }
            }
            if self.i == before {
                break;
            }
        }
        Ok(())
    }

    fn eat(&mut self, c: char) -> bool {
        if self.rest().starts_with(c) {
            self.i += c.len_utf8();
            true
        } else {
            false
        }
    }

    fn ident(&mut self) -> Result<String, String> {
        let mut chars = self.rest().chars();
        let Some(first) = chars.next() else {
            return Err("expected a name".into());
        };
        if !first.is_ascii_alphabetic() && first != '_' {
            return Err(format!("expected a name, found {first}"));
        }
        let mut n = 1;
        for c in chars {
            if c.is_ascii_alphanumeric() || c == '_' {
                n += 1;
            } else {
                break;
            }
        }
        let name = self.rest()[..n].to_string();
        self.i += n;
        Ok(name)
    }

    fn alt(&mut self) -> Result<Expr, String> {
        let mut xs = vec![self.seq()?];
        loop {
            self.skip()?;
            if self.eat('|') {
                xs.push(self.seq()?);
            } else {
                break;
            }
        }
        Ok(one_or_alt(xs))
    }

    fn seq(&mut self) -> Result<Expr, String> {
        let mut xs = Vec::new();
        loop {
            self.skip()?;
            if self.eof() || self.rest().starts_with(['|', ';', ']', '}', ')']) {
                break;
            }
            xs.push(self.atom()?);
        }
        if xs.is_empty() {
            return Err("empty sequence".into());
        }
        Ok(if xs.len() == 1 {
            xs.pop().unwrap()
        } else {
            Expr::Seq(xs)
        })
    }

    fn atom(&mut self) -> Result<Expr, String> {
        self.skip()?;
        if self.eat('[') {
            let inner = self.alt()?;
            self.skip()?;
            if !self.eat(']') {
                return Err("expected ]".into());
            }
            return Ok(Expr::Opt(Box::new(inner)));
        }
        if self.eat('{') {
            let inner = self.alt()?;
            self.skip()?;
            if !self.eat('}') {
                return Err("expected }".into());
            }
            return Ok(Expr::Rep(Box::new(inner)));
        }
        if self.eat('(') {
            let inner = self.alt()?;
            self.skip()?;
            if !self.eat(')') {
                return Err("expected )".into());
            }
            return Ok(inner);
        }
        if self.eat('?') {
            let rest = self.rest();
            let Some(end) = rest.find('?') else {
                return Err("unclosed special".into());
            };
            let text = rest[..end].trim().to_string();
            self.i += end + 1;
            return Ok(Expr::Special(text));
        }
        if self.rest().starts_with('"') || self.rest().starts_with('\'') {
            return Ok(Expr::Term(self.quoted()?));
        }
        Ok(Expr::Nonterm(self.ident()?))
    }

    fn quoted(&mut self) -> Result<String, String> {
        let q = self.rest().chars().next().unwrap();
        self.i += q.len_utf8();
        let rest = self.rest();
        let Some(end) = rest.find(q) else {
            return Err("unclosed terminal".into());
        };
        let text = rest[..end].to_string();
        self.i += end + q.len_utf8();
        Ok(text)
    }
}

fn one_or_alt(xs: Vec<Expr>) -> Expr {
    if xs.len() == 1 {
        xs.into_iter().next().unwrap()
    } else {
        Expr::Alt(xs)
    }
}

pub fn mermaid(expr: &Expr) -> String {
    let mut b = Mer::default();
    let start = b.stamp("start");
    let end_id = b.walk(start, expr);
    let end = b.stamp("end");
    b.edge(end_id, end);
    let mut out = String::from("flowchart LR\n");
    for (id, label) in &b.nodes {
        out.push_str(&format!("  {id}{label}\n"));
    }
    for (a, c, label) in &b.edges {
        if let Some(label) = label {
            out.push_str(&format!("  {a} -->|{label}| {c}\n"));
        } else {
            out.push_str(&format!("  {a} --> {c}\n"));
        }
    }
    out
}

#[derive(Default)]
struct Mer {
    nodes: Vec<(String, String)>,
    edges: Vec<(String, String, Option<String>)>,
    n: usize,
}

impl Mer {
    fn fresh(&mut self) -> String {
        self.n += 1;
        format!("n{}", self.n)
    }

    fn stamp(&mut self, kind: &str) -> String {
        let id = self.fresh();
        let label = if kind == "start" || kind == "end" {
            "(( ))".to_string()
        } else {
            kind.to_string()
        };
        self.nodes.push((id.clone(), label));
        id
    }

    fn token(&mut self, text: &str, terminal: bool) -> String {
        let id = self.fresh();
        let safe = safe_label(text);
        let label = if terminal {
            format!("[\"{safe}\"]")
        } else {
            format!("[/{safe}/]")
        };
        self.nodes.push((id.clone(), label));
        id
    }

    fn edge(&mut self, a: String, b: String) {
        self.edges.push((a, b, None));
    }

    fn walk(&mut self, from: String, expr: &Expr) -> String {
        match expr {
            Expr::Seq(xs) => {
                let mut cur = from;
                for x in xs {
                    cur = self.walk(cur, x);
                }
                cur
            }
            Expr::Alt(xs) => {
                let join = self.stamp("join");
                // The join node is a point, drawn as a small circle.
                if let Some(pos) = self.nodes.iter().position(|(id, _)| id == &join) {
                    self.nodes[pos].1 = "(( ))".into();
                }
                for x in xs {
                    let done = self.walk(from.clone(), x);
                    self.edge(done, join.clone());
                }
                join
            }
            Expr::Opt(x) => {
                let join = self.fresh();
                self.nodes.push((join.clone(), "(( ))".into()));
                let done = self.walk(from.clone(), x);
                self.edge(done, join.clone());
                self.edge(from, join.clone());
                join
            }
            Expr::Rep(x) => {
                let enter = self.fresh();
                self.nodes.push((enter.clone(), "(( ))".into()));
                self.edge(from, enter.clone());
                let done = self.walk(enter.clone(), x);
                self.edges
                    .push((done.clone(), enter.clone(), Some("again".into())));
                done
            }
            Expr::Term(s) => {
                let id = self.token(s, true);
                self.edge(from, id.clone());
                id
            }
            Expr::Nonterm(s) | Expr::Special(s) => {
                let id = self.token(s, false);
                self.edge(from, id.clone());
                id
            }
        }
    }
}

fn safe_label(s: &str) -> String {
    match s {
        "(" => "LPAREN".into(),
        ")" => "RPAREN".into(),
        "[" => "LBRACK".into(),
        "]" => "RBRACK".into(),
        "{" => "LBRACE".into(),
        "}" => "RBRACE".into(),
        "\"" => "QUOTE".into(),
        "\\" => "BACKSLASH".into(),
        _ => s.replace('"', "'").replace('|', "/").replace('\n', " "),
    }
}

struct Gfx {
    w: i32,
    h: i32,
    y: i32,
    body: String,
}

pub fn svg(expr: &Expr) -> String {
    let g = draw(expr);
    let w = g.w + 48;
    let h = g.h.max(28) + 16;
    let y = g.y + 8;
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n\
         <rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n\
         <line x1=\"8\" y1=\"{y}\" x2=\"24\" y2=\"{y}\" stroke=\"#111827\" stroke-width=\"1.5\"/>\n\
         <g transform=\"translate(24 8)\">{}</g>\n\
         <line x1=\"{}\" y1=\"{y}\" x2=\"{}\" y2=\"{y}\" stroke=\"#111827\" stroke-width=\"1.5\"/>\n\
         </svg>\n",
        g.body,
        24 + g.w,
        w - 8
    )
}

fn draw(expr: &Expr) -> Gfx {
    match expr {
        Expr::Seq(xs) => seq(xs),
        Expr::Alt(xs) => choice(xs),
        Expr::Opt(x) => choice_gfx(&[draw(x), pass(24)]),
        Expr::Rep(x) => repeat(&draw(x)),
        Expr::Term(s) => token(s, true),
        Expr::Nonterm(s) | Expr::Special(s) => token(s, false),
    }
}

fn seq(xs: &[Expr]) -> Gfx {
    if xs.is_empty() {
        return pass(24);
    }
    let parts: Vec<Gfx> = xs.iter().map(draw).collect();
    let rail = parts.iter().map(|g| g.y).max().unwrap();
    let below = parts.iter().map(|g| g.h - g.y).max().unwrap();
    let h = rail + below;
    let gap = 18;
    let mut x = 0;
    let mut body = String::new();
    for (i, g) in parts.iter().enumerate() {
        if i > 0 {
            body.push_str(&hline(x, rail, x + gap));
            x += gap;
        }
        let dy = rail - g.y;
        body.push_str(&format!(
            "<g transform=\"translate({x} {dy})\">{}</g>",
            g.body
        ));
        x += g.w;
    }
    Gfx {
        w: x,
        h,
        y: rail,
        body,
    }
}

fn choice(xs: &[Expr]) -> Gfx {
    if xs.is_empty() {
        return pass(24);
    }
    let parts: Vec<Gfx> = xs.iter().map(draw).collect();
    choice_gfx(&parts)
}

fn choice_gfx(parts: &[Gfx]) -> Gfx {
    let gap = 12;
    let arm = 22;
    let inner = parts.iter().map(|g| g.w).max().unwrap_or(0);
    let mut y = 0;
    let mut slots = Vec::new();
    for g in parts {
        slots.push(y);
        y += g.h + gap;
    }
    let h = y - gap;
    let mid = h / 2;
    let w = inner + arm * 2;
    let mut body = String::new();
    body.push_str(&hline(0, mid, arm));
    body.push_str(&hline(arm + inner, mid, w));
    for (g, oy) in parts.iter().zip(slots) {
        let gy = oy + g.y;
        body.push_str(&vline(arm, mid.min(gy), mid.max(gy)));
        body.push_str(&format!(
            "<g transform=\"translate({arm} {oy})\">{}</g>",
            g.body
        ));
        let right = arm + g.w;
        if g.w < inner {
            body.push_str(&hline(right, gy, arm + inner));
        }
        body.push_str(&vline(arm + inner, mid.min(gy), mid.max(gy)));
    }
    Gfx { w, h, y: mid, body }
}

fn repeat(inner: &Gfx) -> Gfx {
    let pad = 16;
    let w = inner.w + pad * 2;
    let h = inner.h + 18;
    let y = inner.y;
    let mut body = format!("<g transform=\"translate({pad} 0)\">{}</g>", inner.body);
    body.push_str(&hline(0, y, pad));
    body.push_str(&hline(pad + inner.w, y, w));
    let bottom = inner.h + 8;
    body.push_str(&vline(pad + inner.w - 4, y, bottom));
    body.push_str(&hline(pad + 4, bottom, pad + inner.w - 4));
    body.push_str(&vline(pad + 4, y, bottom));
    Gfx { w, h, y, body }
}

fn pass(w: i32) -> Gfx {
    Gfx {
        w,
        h: 28,
        y: 14,
        body: hline(0, 14, w),
    }
}

fn token(text: &str, terminal: bool) -> Gfx {
    let shown = if text.is_empty() { " " } else { text };
    let chars = shown.chars().count() as i32;
    let w = chars * 8 + 28;
    let h = 30;
    let fill = if terminal { "#e0e7ff" } else { "#ffffff" };
    let rx = if terminal { 12 } else { 2 };
    let esc = xml_escape(shown);
    let body = format!(
        "<rect x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" rx=\"{rx}\" fill=\"{fill}\" stroke=\"#111827\"/>\
         <text x=\"{}\" y=\"20\" text-anchor=\"middle\" font-family=\"ui-sans-serif,sans-serif\" font-size=\"13\" fill=\"#111827\">{esc}</text>",
        w / 2
    );
    Gfx { w, h, y: 15, body }
}

fn hline(x1: i32, y: i32, x2: i32) -> String {
    format!("<line x1=\"{x1}\" y1=\"{y}\" x2=\"{x2}\" y2=\"{y}\" stroke=\"#111827\" stroke-width=\"1.5\"/>")
}

fn vline(x: i32, y1: i32, y2: i32) -> String {
    format!("<line x1=\"{x}\" y1=\"{y1}\" x2=\"{x}\" y2=\"{y2}\" stroke=\"#111827\" stroke-width=\"1.5\"/>")
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn grammar() -> Grammar {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let syntax = fs::read_to_string(root.join("grammar/syntax.ebnf")).unwrap();
        let lexical = fs::read_to_string(root.join("grammar/lexical.ebnf")).unwrap();
        load(&syntax, &lexical).unwrap()
    }

    #[test]
    fn parses_both_grammars() {
        let g = grammar();
        assert!(g.rule("module").is_some());
        assert!(g.rule("keyword").is_some());
        assert!(g.rule("escape").is_some());
        assert_eq!(g.keywords().len(), 31, "{:?}", g.keywords());
        assert_eq!(
            g.phrases(),
            vec!["is one of", "is not", "for each", "or else"]
        );
    }

    #[test]
    fn diagrams_are_nonempty() {
        let g = grammar();
        let rule = g.rule("let_decl").unwrap();
        assert!(mermaid(&rule.expr).contains("flowchart LR"));
        let picture = svg(&rule.expr);
        assert!(picture.contains("<svg"));
        assert!(picture.contains("let"));
    }
}
