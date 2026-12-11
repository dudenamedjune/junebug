//! Canonical formatter. Same line breaks as tools/printer.py for the English spelling.
use crate::node::Node;
use std::collections::HashMap;

fn prec(e: &Node) -> i32 {
    match e.k().as_str() {
        "fail" | "if" => 0,
        "bin" => match e.str("op").as_deref() {
            Some("orelse") => 1,
            Some("or") => 2,
            Some("and") => 3,
            Some("eq" | "ne" | "lt" | "le" | "gt" | "ge") => 5,
            Some("add" | "sub") => 6,
            Some("mul" | "div" | "mod") => 7,
            _ => 10,
        },
        "not" => 4,
        "neg" | "try" => 8,
        "member" | "call" | "index" | "with" => 9,
        _ => 10,
    }
}

fn op_lit(op: &str) -> String {
    match op {
        "or" => "or",
        "and" => "and",
        "eq" => "is",
        "ne" => "is not",
        "lt" => "<",
        "le" => "<=",
        "gt" => ">",
        "ge" => ">=",
        "add" => "+",
        "sub" => "-",
        "mul" => "*",
        "div" => "/",
        "mod" => "mod",
        "orelse" => "or else",
        _ => op,
    }
    .to_string()
}

fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out
}

pub struct Printer {
    pub spans: HashMap<usize, (usize, usize, usize)>,
    lines: Vec<String>,
}

impl Printer {
    pub fn new() -> Self {
        Printer { spans: HashMap::new(), lines: vec![] }
    }

    fn sym(&self, s: &str) -> String {
        format!(" {s} ")
    }
    fn comma(&self) -> &'static str {
        ", "
    }
    fn colon(&self) -> &'static str {
        ": "
    }

    fn text_node(&self, e: &Node) -> String {
        let mut out = String::from("\"");
        for p in e.list("parts") {
            if p.k() == "_str" {
                out.push_str(&escape(&p.str("s").unwrap_or_default()));
            } else {
                out.push('{');
                out.push_str(&self.expr(&p));
                out.push('}');
            }
        }
        out.push('"');
        out
    }

    fn args(&self, args: &[Node]) -> String {
        let parts: Vec<String> = args.iter().map(|a| {
            let v = a.node("value").unwrap();
            let s = if v.k() == "lambda" { self.lam(&v) } else { self.expr(&v) };
            if let Some(label) = a.str("label") {
                format!("{label}{}{s}", self.colon())
            } else {
                s
            }
        }).collect();
        format!("({})", parts.join(self.comma()))
    }

    fn lam(&self, v: &Node) -> String {
        let ps = v.strs("params");
        let head = if ps.len() == 1 {
            ps[0].clone()
        } else {
            format!("({})", ps.join(self.comma()))
        };
        format!("{head}{}{}", self.sym("=>"), self.expr(&v.node("body").unwrap()))
    }

    fn x(&self, e: &Node, need: i32) -> String {
        let s = self.expr(e);
        if prec(e) >= need { s } else { format!("({s})") }
    }

    fn ty(&self, t: &Node) -> String {
        match t.k().as_str() {
            "tname" => {
                let mut n = String::new();
                if let Some(m) = t.str("module") {
                    n.push_str(&m);
                    n.push('.');
                }
                n.push_str(&t.str("name").unwrap_or_default());
                if !t.has("args") {
                    return n;
                }
                let args = t.list("args");
                let joined = args.iter().map(|a| self.type_arg(a)).collect::<Vec<_>>().join(" and ");
                format!("{n} of {joined}")
            }
            "tmaybe" => format!("{} or nothing", self.base(&t.node("of").unwrap())),
            "tresult" => format!("{} or {}", self.base(&t.node("ok").unwrap()), self.base(&t.node("err").unwrap())),
            "tfn" => {
                let params = t.list("params").iter().map(|p| self.ty(p)).collect::<Vec<_>>().join(self.comma());
                format!("({params}){}{}", self.sym("gives"), self.ty(&t.node("gives").unwrap()))
            }
            other => panic!("type {other}"),
        }
    }

    fn base(&self, t: &Node) -> String {
        if t.k() == "tname" { self.ty(t) } else { format!("({})", self.ty(t)) }
    }

    fn type_arg(&self, t: &Node) -> String {
        if t.k() == "tname" && !t.has("args") { self.ty(t) } else { format!("({})", self.ty(t)) }
    }

    fn expr(&self, e: &Node) -> String {
        match e.k().as_str() {
            "int" => e.int("v").unwrap_or(0).to_string(),
            "float" => e.float("v").unwrap_or_default(),
            "text" => self.text_node(e),
            "bool" => if e.bool("v").unwrap_or(false) { "true" } else { "false" }.into(),
            "nothing" => "nothing".into(),
            "self" => "self".into(),
            "name" | "tref" => e.str("v").unwrap_or_default(),
            "list" => format!("[{}]", e.list("items").iter().map(|i| self.expr(i)).collect::<Vec<_>>().join(self.comma())),
            "member" => format!("{}.{}", self.x(&e.node("obj").unwrap(), 9), e.str("name").unwrap_or_default()),
            "call" => format!("{}{}", self.x(&e.node("fn").unwrap(), 9), self.args(&e.list("args"))),
            "index" => format!("{}[{}]", self.x(&e.node("obj").unwrap(), 9), self.expr(&e.node("idx").unwrap())),
            "with" => {
                let fs = e.list("fields").iter().map(|f| {
                    format!("{}{}{}", f.str("name").unwrap_or_default(), self.colon(), self.expr(&f.node("value").unwrap()))
                }).collect::<Vec<_>>().join(self.comma());
                format!("{} with ({fs})", self.x(&e.node("obj").unwrap(), 9))
            }
            "neg" => format!("-{}", self.x(&e.node("x").unwrap(), 8)),
            "try" => format!("try {}", self.x(&e.node("x").unwrap(), 8)),
            "not" => format!("not {}", self.x(&e.node("x").unwrap(), 4)),
            "fail" => format!("fail {}", self.expr(&e.node("x").unwrap())),
            "if" => {
                let mut out = String::new();
                for (i, b) in e.list("branches").iter().enumerate() {
                    if i > 0 {
                        out.push_str(" else ");
                    }
                    out.push_str("if ");
                    out.push_str(&self.expr(&b.node("cond").unwrap()));
                    out.push_str(&self.sym("then"));
                    let body = b.list("body");
                    out.push_str(&self.expr(&body[0].node("expr").unwrap()));
                }
                out.push_str(" else ");
                let els = e.list("else");
                out.push_str(&self.expr(&els[0].node("expr").unwrap()));
                out
            }
            "bin" => {
                let op = e.str("op").unwrap_or_default();
                let p = prec(e);
                let s = self.sym(&op_lit(&op));
                let l = e.node("l").unwrap();
                let r = e.node("r").unwrap();
                if op == "orelse" {
                    format!("{}{s}{}", self.x(&l, 2), self.expr(&r))
                } else if p == 5 {
                    format!("{}{s}{}", self.x(&l, 6), self.x(&r, 6))
                } else {
                    format!("{}{s}{}", self.x(&l, p), self.x(&r, p + 1))
                }
            }
            "lambda" => self.lam(e),
            other => panic!("expr {other}"),
        }
    }

    fn chain_lines(&self, e: &Node) -> Option<Vec<String>> {
        let mut links = Vec::new();
        let mut cur = e.clone();
        while matches!(cur.k().as_str(), "member" | "call" | "index" | "with") {
            let next = if cur.k() == "call" { cur.node("fn") } else { cur.node("obj") };
            links.push(cur);
            cur = next?;
        }
        links.reverse();
        let mut segs: Vec<(usize, bool)> = Vec::new();
        for (i, l) in links.iter().enumerate() {
            if l.k() == "member" {
                let nxt = links.get(i + 1);
                let lam = nxt.is_some_and(|n| n.k() == "call" && n.list("args").iter().any(|a| a.node("value").is_some_and(|v| v.k() == "lambda")));
                segs.push((i, lam));
            }
        }
        if segs.iter().filter(|(_, lam)| *lam).count() < 2 {
            return None;
        }
        let first = segs.iter().find(|(_, lam)| *lam).map(|(i, _)| *i).unwrap();
        let mut lines = Vec::new();
        if first > 0 {
            lines.push(self.expr(&links[first - 1]));
        } else {
            lines.push(self.x(&cur, 9));
        }
        let breaks: Vec<usize> = segs.iter().filter(|(i, _)| *i >= first).map(|(i, _)| *i).collect();
        for (bi, start) in breaks.iter().copied().enumerate() {
            let end = breaks.get(bi + 1).copied().unwrap_or(links.len());
            let mut s = String::new();
            for l in &links[start..end] {
                match l.k().as_str() {
                    "member" => {
                        s.push('.');
                        s.push_str(&l.str("name").unwrap_or_default());
                    }
                    "call" => s.push_str(&self.args(&l.list("args"))),
                    "index" => s.push_str(&format!("[{}]", self.expr(&l.node("idx").unwrap()))),
                    _ => {
                        let fs = l.list("fields").iter().map(|f| {
                            format!("{}{}{}", f.str("name").unwrap_or_default(), self.colon(), self.expr(&f.node("value").unwrap()))
                        }).collect::<Vec<_>>().join(self.comma());
                        s.push_str(&format!(" with ({fs})"));
                    }
                }
            }
            lines.push(s);
        }
        Some(lines)
    }

    fn top_expr(&self, e: &Node) -> Vec<String> {
        if matches!(e.k().as_str(), "member" | "call") {
            if let Some(cl) = self.chain_lines(e) {
                return cl;
            }
        }
        vec![self.expr(e)]
    }

    fn out(&mut self, depth: usize, s: &str, note: Option<&str>) {
        let mut s = s.to_string();
        if let Some(note) = note {
            s.push_str(" --");
            if !note.is_empty() {
                s.push(' ');
                s.push_str(note);
            }
        }
        if s.is_empty() {
            self.lines.push(String::new());
        } else {
            self.lines.push(format!("{}{s}", "  ".repeat(depth)));
        }
    }

    fn emit_expr_line(&mut self, depth: usize, prefix: &str, e: &Node, note: Option<String>) {
        let parts = self.top_expr(e);
        if parts.len() == 1 {
            self.out(depth, &format!("{prefix}{}", parts[0]), note.as_deref());
            return;
        }
        self.out(depth, &format!("{prefix}{}", parts[0]), None);
        for p in &parts[1..parts.len() - 1] {
            self.out(depth + 1, p, None);
        }
        self.out(depth + 1, parts.last().unwrap(), note.as_deref());
    }

    fn block(&mut self, stmts: &[Node], depth: usize) {
        for s in stmts {
            self.stmt(s, depth);
        }
    }

    fn let_text(&self, s: &Node) -> String {
        let mut name = format!("let {}", s.str("name").unwrap_or_default());
        if let Some(t) = s.node("type") {
            name.push_str(&self.colon());
            name.push_str(&self.ty(&t));
        }
        format!("{name}{}", self.sym("be"))
    }

    fn fn_head(&self, s: &Node) -> String {
        let mut h = String::new();
        if s.bool("export").unwrap_or(false) {
            h.push_str("export ");
        }
        h.push_str("to ");
        h.push_str(&s.str("name").unwrap_or_default());
        let params = s.list("params");
        if !params.is_empty() {
            let ps = params.iter().map(|p| {
                format!("{}{}{}", p.str("name").unwrap_or_default(), self.colon(), self.ty(&p.node("type").unwrap()))
            }).collect::<Vec<_>>().join(self.comma());
            h.push('(');
            h.push_str(&ps);
            h.push(')');
        }
        if let Some(g) = s.node("gives") {
            h.push_str(" gives ");
            h.push_str(&self.ty(&g));
        }
        if s.has("where") {
            let cs = s.list("where").iter().map(|c| {
                format!("{}{}{}", c.str("var").unwrap_or_default(), self.colon(), c.strs("protocols").join(" and "))
            }).collect::<Vec<_>>().join(self.comma());
            h.push_str(" where ");
            h.push_str(&cs);
        }
        h
    }

    pub fn stmt(&mut self, s: &Node, depth: usize) {
        let start = self.lines.len();
        self.stmt_inner(s, depth);
        self.spans.insert(s.ptr(), (start + 1, self.lines.len(), depth));
    }

    fn stmt_inner(&mut self, s: &Node, depth: usize) {
        let note = s.str("note");
        match s.k().as_str() {
            "comment" => {
                let text = s.str("text").unwrap_or_default();
                let line = if text.is_empty() { "--".into() } else { format!("-- {text}") };
                self.out(depth, &line, None);
            }
            "blank" => self.lines.push(String::new()),
            "use" => {
                let mut line = format!("use {}", s.strs("path").join("."));
                if let Some(alias) = s.str("alias") {
                    line.push_str(" as ");
                    line.push_str(&alias);
                }
                self.out(depth, &line, note.as_deref());
            }
            "let" => {
                let pre = if s.bool("export").unwrap_or(false) { "export " } else { "" };
                let prefix = format!("{pre}{}", self.let_text(s));
                self.emit_expr_line(depth, &prefix, &s.node("value").unwrap(), note);
            }
            "fn" => {
                if !s.has("body") {
                    self.out(depth, &self.fn_head(s), note.as_deref());
                    return;
                }
                self.out(depth, &self.fn_head(s), note.as_deref());
                self.block(&s.list("body"), depth + 1);
            }
            "struct" | "enum" | "protocol" => {
                let k = s.k();
                let mut h = String::new();
                if s.bool("export").unwrap_or(false) {
                    h.push_str("export ");
                }
                if k == "protocol" {
                    h.push_str("protocol ");
                } else {
                    h.push_str("type ");
                }
                h.push_str(&s.str("name").unwrap_or_default());
                if s.has("vars") {
                    h.push_str(" of ");
                    h.push_str(&s.strs("vars").join(" and "));
                }
                if s.has("conforms") {
                    h.push_str(&self.colon());
                    h.push_str(&s.strs("conforms").join(self.comma()));
                }
                let tail = match k.as_str() {
                    "struct" => Some("has"),
                    "enum" => Some("is one of"),
                    _ => None,
                };
                if let Some(tail) = tail {
                    h.push(' ');
                    h.push_str(tail);
                }
                self.out(depth, &h, note.as_deref());
                let members = if k == "enum" { s.list("cases") } else { s.list("members") };
                for m in &members {
                    self.stmt(m, depth + 1);
                }
            }
            "field" => {
                let line = format!("{}{}{}", s.str("name").unwrap_or_default(), self.colon(), self.ty(&s.node("type").unwrap()));
                self.out(depth, &line, note.as_deref());
            }
            "case" => {
                let mut line = s.str("name").unwrap_or_default();
                if s.has("params") {
                    let ps = s.list("params").iter().map(|p| {
                        format!("{}{}{}", p.str("name").unwrap_or_default(), self.colon(), self.ty(&p.node("type").unwrap()))
                    }).collect::<Vec<_>>().join(self.comma());
                    line.push('(');
                    line.push_str(&ps);
                    line.push(')');
                }
                self.out(depth, &line, note.as_deref());
            }
            "test" => {
                let header = format!("test {}", self.text_node(&text_of(&s.str("name").unwrap_or_default())));
                self.out(depth, &header, note.as_deref());
                self.block(&s.list("body"), depth + 1);
            }
            "guard" => {
                let line = format!("guard {} else {}", self.expr(&s.node("cond").unwrap()), self.expr(&s.node("else").unwrap()));
                self.out(depth, &line, note.as_deref());
            }
            "for" => {
                let header = format!("for each {} in {}", s.str("var").unwrap_or_default(), self.expr(&s.node("iter").unwrap()));
                self.out(depth, &header, note.as_deref());
                self.block(&s.list("body"), depth + 1);
            }
            "if" => {
                for (i, b) in s.list("branches").iter().enumerate() {
                    let kw = if i == 0 { "if".to_string() } else { "else if".to_string() };
                    let header = format!("{kw} {}", self.expr(&b.node("cond").unwrap()));
                    self.out(depth, &header, b.str("note").as_deref());
                    self.block(&b.list("body"), depth + 1);
                }
                if s.has("else") {
                    self.out(depth, "else", s.str("else_note").as_deref());
                    self.block(&s.list("else"), depth + 1);
                }
            }
            "match" => {
                let header = format!("match {}", self.expr(&s.node("subject").unwrap()));
                self.out(depth, &header, note.as_deref());
                for a in &s.list("arms") {
                    self.stmt(a, depth + 1);
                }
            }
            "arm" => {
                let mut head = self.pattern(&s.node("pattern").unwrap());
                if let Some(g) = s.node("guard") {
                    head.push_str(" if ");
                    head.push_str(&self.expr(&g));
                }
                if s.has("block") {
                    let mut arrow = self.sym("=>");
                    while arrow.ends_with(' ') {
                        arrow.pop();
                    }
                    self.out(depth, &format!("{head}{arrow}"), note.as_deref());
                    self.block(&s.list("block"), depth + 1);
                } else {
                    let prefix = format!("{head}{}", self.sym("=>"));
                    self.emit_expr_line(depth, &prefix, &s.node("value").unwrap(), note);
                }
            }
            "do" => {
                let e = s.node("expr").unwrap();
                if e.k() == "if" {
                    self.stmt(&e, depth);
                    return;
                }
                self.emit_expr_line(depth, "", &e, note);
            }
            other => panic!("stmt {other}"),
        }
    }

    fn pattern(&self, p: &Node) -> String {
        match p.k().as_str() {
            "pwild" => "_".into(),
            "pnothing" => "nothing".into(),
            "plit" => {
                let v = p.node("value").unwrap();
                if v.k() == "int" && v.int("v").unwrap_or(0) < 0 {
                    format!("-{}", -v.int("v").unwrap())
                } else {
                    self.expr(&v)
                }
            }
            _ => {
                let mut s = p.str("name").unwrap_or_default();
                if p.has("binders") {
                    s.push('(');
                    s.push_str(&p.strs("binders").join(self.comma()));
                    s.push(')');
                }
                s
            }
        }
    }

    pub fn joined(&self) -> String {
        self.lines.join("\n")
    }

    pub fn module(&mut self, tree: &Node) -> String {
        for it in &tree.list("items") {
            self.stmt(it, 0);
        }
        let mut out = self.lines.join("\n");
        out.push('\n');
        out
    }
}

fn text_of(s: &str) -> Node {
    let n = Node::new("text");
    let part = Node::new("_str");
    part.set("s", crate::node::s(s));
    n.set("parts", crate::node::ls(if s.is_empty() { vec![] } else { vec![part] }));
    n
}

pub fn render(tree: &Node) -> String {
    Printer::new().module(tree)
}
