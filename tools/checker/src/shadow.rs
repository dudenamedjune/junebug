//! JB2012: a name is bound once per function. Same results as tools/shadow.py.
use crate::lex::{self, Kind};
use crate::node::{Node, Slot};
use crate::parse;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

type Pos = (usize, usize, usize);

fn kind_word(kind: &str) -> &'static str {
    match kind {
        "let" => "`let`",
        "param" => "a parameter",
        "for" => "a `for each` variable",
        "lambda" => "a lambda parameter",
        "binder" => "a match binder",
        _ => kind_word_fallback(),
    }
}

fn kind_word_fallback() -> &'static str {
    "a binding"
}

struct Positions {
    toks: Vec<lex::Tok>,
    i: usize,
}

impl Positions {
    fn new(src: &str) -> Self {
        let toks = lex::lex(src).unwrap_or_default();
        let toks = toks
            .into_iter()
            .filter(|t| !matches!(t.kind, Kind::Newline | Kind::Indent | Kind::Dedent | Kind::Blank))
            .collect();
        Positions { toks, i: 0 }
    }

    fn take(&mut self, word: &str) -> Option<Pos> {
        while self.i < self.toks.len() {
            let t = &self.toks[self.i];
            self.i += 1;
            if t.value == word && matches!(t.kind, Kind::LName | Kind::UName) {
                return Some((t.line, t.col, t.col + word.chars().count()));
            }
        }
        None
    }
}

struct Ann {
    pos: HashMap<usize, Pos>,
    ppos: HashMap<usize, Vec<Option<Pos>>>,
    binders: HashMap<usize, Vec<(String, Option<Pos>)>>,
}

struct Walk<'a> {
    pos: Positions,
    ann: Ann,
    cases: HashSet<String>,
    _life: std::marker::PhantomData<&'a ()>,
}

impl Walk<'_> {
    fn typ(&mut self, t: &Node) {
        if let Some(m) = t.str("module") {
            self.pos.take(&m);
        }
        let fields = t.fields();
        for (k, slot) in fields {
            if k == "k" || k == "module" || k.starts_with('_') {
                continue;
            }
            match slot {
                Slot::Node(n) => self.typ(&n),
                Slot::List(xs) => {
                    for c in xs {
                        self.typ(&c);
                    }
                }
                _ => {}
            }
        }
    }

    fn expr(&mut self, e: &Node) {
        if e.k().is_empty() {
            return;
        }
        match e.k().as_str() {
            "name" => {
                let v = e.str("v").unwrap_or_default();
                if let Some(p) = self.pos.take(&v) {
                    self.ann.pos.insert(e.ptr(), p);
                }
            }
            "lambda" => {
                let mut pp = Vec::new();
                for p in e.strs("params") {
                    pp.push(self.pos.take(&p));
                }
                self.ann.ppos.insert(e.ptr(), pp);
                if let Some(body) = e.node("body") {
                    self.expr(&body);
                }
            }
            "call" => {
                if let Some(f) = e.node("fn") {
                    self.expr(&f);
                }
                for a in e.list("args") {
                    if let Some(label) = a.str("label") {
                        self.pos.take(&label);
                    }
                    if let Some(v) = a.node("value") {
                        self.expr(&v);
                    }
                }
            }
            "member" => {
                if let Some(obj) = e.node("obj") {
                    self.expr(&obj);
                }
                if let Some(name) = e.str("name") {
                    self.pos.take(&name);
                }
            }
            "with" => {
                if let Some(obj) = e.node("obj") {
                    self.expr(&obj);
                }
                for f in e.list("fields") {
                    if let Some(name) = f.str("name") {
                        self.pos.take(&name);
                    }
                    if let Some(v) = f.node("value") {
                        self.expr(&v);
                    }
                }
            }
            "if" => {
                for b in e.list("branches") {
                    if let Some(c) = b.node("cond") {
                        self.expr(&c);
                    }
                    self.block(&b.list("body"));
                }
                if e.has("else") {
                    self.block(&e.list("else"));
                }
            }
            _ => {
                let fields = e.fields();
                for (key, slot) in fields {
                    if key.starts_with('_') || key == "k" {
                        continue;
                    }
                    match slot {
                        Slot::Node(n) => self.expr(&n),
                        Slot::List(xs) => {
                            for c in xs {
                                if c.has("k") {
                                    self.expr(&c);
                                } else if let Some(v) = c.node("value") {
                                    self.expr(&v);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn pattern(&mut self, p: &Node) {
        if p.k() != "pcase" {
            return;
        }
        let name = p.str("name").unwrap_or_default();
        let here = self.pos.take(&name);
        let mut out = Vec::new();
        if p.has("binders") {
            for b in p.strs("binders") {
                let bp = self.pos.take(&b);
                if b != "_" {
                    out.push((b, bp));
                }
            }
        } else if !self.cases.contains(&name) && name != "ok" && name != "failed" {
            out.push((name, here));
        }
        self.ann.binders.insert(p.ptr(), out);
    }

    fn block(&mut self, stmts: &[Node]) {
        for s in stmts {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &Node) {
        match s.k().as_str() {
            "let" => {
                if let Some(name) = s.str("name") {
                    if let Some(p) = self.pos.take(&name) {
                        self.ann.pos.insert(s.ptr(), p);
                    }
                }
                if let Some(t) = s.node("type") {
                    self.typ(&t);
                }
                if let Some(v) = s.node("value") {
                    self.expr(&v);
                }
            }
            "guard" => {
                if let Some(c) = s.node("cond") {
                    self.expr(&c);
                }
                if let Some(e) = s.node("else") {
                    self.expr(&e);
                }
            }
            "for" => {
                if let Some(name) = s.str("var") {
                    if let Some(p) = self.pos.take(&name) {
                        self.ann.pos.insert(s.ptr(), p);
                    }
                }
                if let Some(it) = s.node("iter") {
                    self.expr(&it);
                }
                self.block(&s.list("body"));
            }
            "if" => self.expr(s),
            "match" => {
                if let Some(sub) = s.node("subject") {
                    self.expr(&sub);
                }
                let arms = s.list("arms");
                for a in &arms {
                    if a.k() != "arm" {
                        continue;
                    }
                    if let Some(pat) = a.node("pattern") {
                        self.pattern(&pat);
                    }
                    if let Some(g) = a.node("guard") {
                        self.expr(&g);
                    }
                    if let Some(v) = a.node("value") {
                        self.expr(&v);
                    } else {
                        self.block(&a.list("block"));
                    }
                }
            }
            "do" => {
                if let Some(e) = s.node("expr") {
                    self.expr(&e);
                }
            }
            _ => {}
        }
    }

    fn fn_item(&mut self, f: &Node) {
        if let Some(name) = f.str("name") {
            self.pos.take(&name);
        }
        for p in f.list("params") {
            if let Some(name) = p.str("name") {
                if let Some(at) = self.pos.take(&name) {
                    self.ann.pos.insert(p.ptr(), at);
                }
            }
            if let Some(t) = p.node("type") {
                self.typ(&t);
            }
        }
        if let Some(g) = f.node("gives") {
            self.typ(&g);
        }
        if f.has("body") {
            self.block(&f.list("body"));
        }
    }
}

fn attach(module: &Node, src: &str) -> Ann {
    let mut cases = HashSet::new();
    for it in module.list("items") {
        if it.k() == "enum" {
            for c in it.list("cases") {
                if c.k() == "case" {
                    if let Some(name) = c.str("name") {
                        cases.insert(name);
                    }
                }
            }
        }
    }
    let mut w = Walk {
        pos: Positions::new(src),
        ann: Ann { pos: HashMap::new(), ppos: HashMap::new(), binders: HashMap::new() },
        cases,
        _life: std::marker::PhantomData,
    };
    for it in module.list("items") {
        match it.k().as_str() {
            "use" => {
                for s in it.strs("path") {
                    w.pos.take(&s);
                }
                if let Some(alias) = it.str("alias") {
                    w.pos.take(&alias);
                }
            }
            "fn" => w.fn_item(&it),
            "test" => w.block(&it.list("body")),
            "struct" | "protocol" | "enum" => {
                let members = if it.k() == "enum" { it.list("cases") } else { it.list("members") };
                for m in members {
                    match m.k().as_str() {
                        "fn" => w.fn_item(&m),
                        "let" => w.stmt(&m),
                        "field" => {
                            if let Some(name) = m.str("name") {
                                w.pos.take(&name);
                            }
                            if let Some(t) = m.node("type") {
                                w.typ(&t);
                            }
                        }
                        "case" => {
                            if let Some(name) = m.str("name") {
                                w.pos.take(&name);
                            }
                            for p in m.list("params") {
                                if let Some(name) = p.str("name") {
                                    w.pos.take(&name);
                                }
                                if let Some(t) = p.node("type") {
                                    w.typ(&t);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            "let" => w.stmt(&it),
            _ => {}
        }
    }
    w.ann
}

struct Rec {
    name: String,
    kind: String,
    pos: Option<Pos>,
    uses: Vec<Option<Pos>>,
}

struct Finding {
    later: Rc<RefCell<Rec>>,
    earlier: Rc<RefCell<Rec>>,
    unit_names: HashSet<String>,
}

struct Scope {
    parent: Option<Rc<RefCell<Scope>>>,
    names: HashMap<String, Rc<RefCell<Rec>>>,
}

impl Scope {
    fn new(parent: Option<Rc<RefCell<Scope>>>) -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Scope { parent, names: HashMap::new() }))
    }

    fn lookup(this: &Rc<RefCell<Scope>>, name: &str) -> Option<Rc<RefCell<Rec>>> {
        let mut cur = Some(this.clone());
        while let Some(s) = cur {
            if let Some(hit) = s.borrow().names.get(name).cloned() {
                return Some(hit);
            }
            cur = s.borrow().parent.clone();
        }
        None
    }
}

struct Analyze<'a> {
    ann: &'a Ann,
    findings: Vec<Finding>,
    all_names: HashSet<String>,
    bindings_unused: Vec<Rc<RefCell<Rec>>>,
}

impl Analyze<'_> {
    fn record(&mut self, name: &str, kind: &str, pos: Option<Pos>, scope: &Rc<RefCell<Scope>>) {
        let rec = Rc::new(RefCell::new(Rec { name: name.into(), kind: kind.into(), pos, uses: vec![] }));
        self.all_names.insert(name.into());
        let earlier = Scope::lookup(scope, name);
        if let Some(earlier) = earlier {
            self.findings.push(Finding { later: rec.clone(), earlier, unit_names: HashSet::new() });
        }
        scope.borrow_mut().names.insert(name.into(), rec.clone());
        self.bindings_unused.push(rec);
    }

    fn expr(&mut self, e: &Node, scope: &Rc<RefCell<Scope>>) {
        if e.k().is_empty() {
            return;
        }
        match e.k().as_str() {
            "name" => {
                let v = e.str("v").unwrap_or_default();
                self.all_names.insert(v.clone());
                if let Some(b) = Scope::lookup(scope, &v) {
                    b.borrow_mut().uses.push(self.ann.pos.get(&e.ptr()).copied());
                }
            }
            "lambda" => {
                let inner = Scope::new(Some(scope.clone()));
                let params = e.strs("params");
                let pp = self.ann.ppos.get(&e.ptr()).cloned().unwrap_or_default();
                for (i, p) in params.iter().enumerate() {
                    let at = pp.get(i).copied().flatten();
                    self.record(p, "lambda", at, &inner);
                }
                if let Some(body) = e.node("body") {
                    self.expr(&body, &inner);
                }
            }
            "if" => {
                for b in e.list("branches") {
                    if let Some(c) = b.node("cond") {
                        self.expr(&c, scope);
                    }
                    self.block(&b.list("body"), &Scope::new(Some(scope.clone())));
                }
                if e.has("else") {
                    self.block(&e.list("else"), &Scope::new(Some(scope.clone())));
                }
            }
            "call" => {
                if let Some(f) = e.node("fn") {
                    self.expr(&f, scope);
                }
                for a in e.list("args") {
                    if let Some(v) = a.node("value") {
                        self.expr(&v, scope);
                    }
                }
            }
            "member" => {
                if let Some(obj) = e.node("obj") {
                    self.expr(&obj, scope);
                }
            }
            "with" => {
                if let Some(obj) = e.node("obj") {
                    self.expr(&obj, scope);
                }
                for f in e.list("fields") {
                    if let Some(v) = f.node("value") {
                        self.expr(&v, scope);
                    }
                }
            }
            "text" => {
                for p in e.list("parts") {
                    self.expr(&p, scope);
                }
            }
            _ => {
                let fields = e.fields();
                for (key, slot) in fields {
                    if key.starts_with('_') || key == "k" {
                        continue;
                    }
                    match slot {
                        Slot::Node(n) => self.expr(&n, scope),
                        Slot::List(xs) => {
                            for c in xs {
                                self.expr(&c, scope);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn block(&mut self, stmts: &[Node], scope: &Rc<RefCell<Scope>>) {
        for s in stmts {
            match s.k().as_str() {
                "let" => {
                    if let Some(v) = s.node("value") {
                        self.expr(&v, scope);
                    }
                    self.record(&s.str("name").unwrap_or_default(), "let", self.ann.pos.get(&s.ptr()).copied(), scope);
                }
                "guard" => {
                    if let Some(c) = s.node("cond") {
                        self.expr(&c, scope);
                    }
                    if let Some(e) = s.node("else") {
                        self.expr(&e, scope);
                    }
                }
                "for" => {
                    if let Some(it) = s.node("iter") {
                        self.expr(&it, scope);
                    }
                    let inner = Scope::new(Some(scope.clone()));
                    self.record(&s.str("var").unwrap_or_default(), "for", self.ann.pos.get(&s.ptr()).copied(), &inner);
                    self.block(&s.list("body"), &inner);
                }
                "if" => self.expr(s, scope),
                "match" => {
                    if let Some(sub) = s.node("subject") {
                        self.expr(&sub, scope);
                    }
                    for a in s.list("arms") {
                        if a.k() != "arm" {
                            continue;
                        }
                        let inner = Scope::new(Some(scope.clone()));
                        if let Some(pat) = a.node("pattern") {
                            for (b, bp) in self.ann.binders.get(&pat.ptr()).cloned().unwrap_or_default() {
                                self.record(&b, "binder", bp, &inner);
                            }
                        }
                        if let Some(g) = a.node("guard") {
                            self.expr(&g, &inner);
                        }
                        if let Some(v) = a.node("value") {
                            self.expr(&v, &inner);
                        } else {
                            self.block(&a.list("block"), &inner);
                        }
                    }
                }
                "do" => {
                    if let Some(e) = s.node("expr") {
                        self.expr(&e, scope);
                    }
                }
                _ => {}
            }
        }
    }
}

fn word_at(line: &str, col: usize, name: &str) -> bool {
    let chars: Vec<char> = line.chars().collect();
    let start = col.saturating_sub(1);
    if start >= chars.len() {
        return false;
    }
    let got: String = chars.iter().skip(start).take(name.chars().count()).collect();
    if got != name {
        return false;
    }
    let before = if start >= 1 { chars[start - 1] } else { '\0' };
    let after_i = start + name.chars().count();
    let after = if after_i < chars.len() { chars[after_i] } else { '\0' };
    let word = |c: char| c.is_ascii_alphanumeric();
    !(start >= 1 && word(before)) && !(after_i < chars.len() && word(after))
}

fn fresh_name(name: &str, taken: &HashSet<String>) -> String {
    let mut i = 2;
    loop {
        let cand = format!("{name}{i}");
        if !taken.contains(&cand) {
            return cand;
        }
        i += 1;
    }
}

pub fn check(src: &str, file: &str) -> Result<Vec<Value>, parse::ParseError> {
    let module = parse(src)?;
    let ann = attach(&module, src);
    let lines: Vec<&str> = src.split('\n').collect();
    let mut findings: Vec<Finding> = Vec::new();
    let mut units = Vec::new();
    for it in module.list("items") {
        match it.k().as_str() {
            "fn" | "test" | "let" => units.push(it),
            "struct" | "protocol" => {
                for m in it.list("members") {
                    if m.k() == "fn" || m.k() == "let" {
                        units.push(m);
                    }
                }
            }
            _ => {}
        }
    }
    for u in units {
        let mut az = Analyze { ann: &ann, findings: Vec::new(), all_names: HashSet::new(), bindings_unused: Vec::new() };
        // python appends into the shared list, then overwrites unit_names on every finding so far
        std::mem::swap(&mut az.findings, &mut findings);
        let root = Scope::new(None);
        match u.k().as_str() {
            "fn" => {
                for p in u.list("params") {
                    az.record(&p.str("name").unwrap_or_default(), "param", ann.pos.get(&p.ptr()).copied(), &root);
                }
                if u.has("body") {
                    az.block(&u.list("body"), &root);
                }
            }
            "test" => az.block(&u.list("body"), &root),
            "let" => az.block(&[u], &root),
            _ => {}
        }
        let names = az.all_names.clone();
        findings = az.findings;
        for f in &mut findings {
            f.unit_names = names.clone();
        }
    }
    let mut out = Vec::new();
    for f in findings {
        let later = f.later.borrow();
        let earlier = f.earlier.borrow();
        let new = fresh_name(&later.name, &f.unit_names);
        let mut edits = Vec::new();
        let spots = std::iter::once(later.pos).chain(later.uses.iter().copied());
        for p in spots {
            if let Some((line, col, end_col)) = p {
                let text = lines.get(line - 1).copied().unwrap_or("");
                if word_at(text, col, &later.name) {
                    edits.push(json!({"line": line, "col": col, "end_col": end_col, "text": new}));
                }
            }
        }
        let pos = later.pos.unwrap_or((1, 1, 1));
        let epos = earlier.pos.unwrap_or((1, 1, 1));
        out.push(json!({
            "code": "JB2012",
            "severity": "error",
            "file": file,
            "line": pos.0,
            "end_line": pos.0,
            "col": pos.1,
            "message": format!("`{}` is bound again here ({}); it is already bound on line {} ({})", later.name, kind_word(&later.kind), epos.0, kind_word(&earlier.kind)),
            "because": "a name is bound once per function. a second binding with the same name reads as an update of the first, and it is not: the first never changes. give the new value its own name.",
            "fix": {"title": format!("rename this `{}` to `{new}`", later.name), "edits": edits},
        }));
    }
    out.sort_by(|a, b| {
        let la = a["line"].as_u64().unwrap_or(0);
        let lb = b["line"].as_u64().unwrap_or(0);
        let ca = a["col"].as_u64().unwrap_or(0);
        let cb = b["col"].as_u64().unwrap_or(0);
        (la, ca).cmp(&(lb, cb))
    });
    Ok(out)
}
