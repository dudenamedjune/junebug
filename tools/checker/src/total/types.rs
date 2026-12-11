//! Compile-time rules for JCP-0004.
//! `and` / `or` / `not` are `Bool` only (JB2016). `try` on a non-or type is
//! JB2018; a mismatched enclosing `gives` is JB2007. `or else` on a non-or
//! left operand is JB2019; an impossible result type is JB2020. A `Map` or
//! `Set` key that contains a `Float` is JB2017.

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use crate::node::Node;
use crate::parse::{self, ParseError};
use crate::print::Printer;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Ty {
    Int,
    Float,
    Bool,
    Text,
    Nothing,
    Never,
    Named(String),
    List(Box<Ty>),
    Map(Box<Ty>, Box<Ty>),
    Set(Box<Ty>),
    Maybe(Box<Ty>),
    Result(Box<Ty>, Box<Ty>),
    Fun,
    Unknown,
}

struct CaseDef {
    name: String,
    fields: Vec<Ty>,
}

struct Nominal {
    parts: Vec<Ty>,
    cases: Vec<CaseDef>,
    payload_less: bool,
}

struct Typed {
    ty: Ty,
    failed: bool,
}

pub struct Analysis {
    pub errors: Vec<Value>,
    pub body: Option<String>,
}

struct Cx {
    errors: Vec<Value>,
    seen: HashSet<(usize, String)>,
    spans: HashMap<usize, (usize, usize, usize)>,
    nominals: HashMap<String, Nominal>,
    file: String,
    body: Option<String>,
}

pub fn analyze(src: &str, file: &str) -> Result<Analysis, ParseError> {
    let tree = parse::parse(src)?;
    let mut printer = Printer::new();
    printer.module(&tree);
    let mut cx = Cx {
        errors: Vec::new(),
        seen: HashSet::new(),
        spans: printer.spans,
        nominals: HashMap::new(),
        file: file.to_string(),
        body: None,
    };
    cx.collect(&tree);
    for item in tree.list("items") {
        cx.walk_item(&item);
    }
    Ok(Analysis {
        errors: cx.errors,
        body: cx.body,
    })
}

impl Cx {
    fn line_of(&self, n: &Node, fallback: usize) -> usize {
        self.spans.get(&n.ptr()).map(|s| s.0).unwrap_or(fallback)
    }

    fn err(&mut self, line: usize, code: &str, message: &str) {
        if !self.seen.insert((line, code.to_string())) {
            return;
        }
        self.errors.push(json!({
            "code": code,
            "severity": "error",
            "file": self.file,
            "line": line,
            "end_line": line,
            "message": message,
        }));
    }

    fn collect(&mut self, module: &Node) {
        for item in module.list("items") {
            match item.k().as_str() {
                "struct" => self.collect_struct(&item),
                "enum" => self.collect_enum(&item),
                _ => {}
            }
        }
    }

    fn collect_struct(&mut self, n: &Node) {
        let name = n.str("name").unwrap_or_default();
        let members = n.list("members");
        let mut env = HashMap::new();
        let mut parts = Vec::new();
        for m in &members {
            if m.k() == "field" {
                let ty = from_node(&m.node("type").unwrap());
                env.insert(m.str("name").unwrap_or_default(), ty.clone());
                parts.push(ty);
            }
        }
        for m in &members {
            if m.k() != "let" {
                continue;
            }
            let ty = if let Some(t) = m.node("type") {
                from_node(&t)
            } else if let Some(v) = m.node("value") {
                self.type_expr(&v, 1, &env, None, false).ty
            } else {
                Ty::Unknown
            };
            parts.push(ty);
        }
        self.nominals.insert(
            name,
            Nominal {
                parts,
                cases: Vec::new(),
                payload_less: false,
            },
        );
    }

    fn collect_enum(&mut self, n: &Node) {
        let name = n.str("name").unwrap_or_default();
        let mut cases = Vec::new();
        let mut parts = Vec::new();
        for c in n.list("cases") {
            if c.k() != "case" {
                continue;
            }
            let fields: Vec<Ty> = c
                .list("params")
                .iter()
                .map(|p| from_node(&p.node("type").unwrap()))
                .collect();
            parts.extend(fields.clone());
            cases.push(CaseDef {
                name: c.str("name").unwrap_or_default(),
                fields,
            });
        }
        let payload_less = !cases.is_empty() && cases.iter().all(|c| c.fields.is_empty());
        self.nominals.insert(
            name,
            Nominal {
                parts,
                cases,
                payload_less,
            },
        );
    }

    fn walk_item(&mut self, n: &Node) {
        let line = self.line_of(n, 1);
        match n.k().as_str() {
            "fn" => self.walk_fn(n, line, true),
            "struct" | "enum" => self.walk_type_item(n, line),
            "let" => {
                let mut env = HashMap::new();
                self.walk_let(n, line, &mut env);
            }
            _ => {}
        }
    }

    fn walk_type_item(&mut self, n: &Node, fallback: usize) {
        let members = if n.k() == "enum" {
            n.list("cases")
        } else {
            n.list("members")
        };
        for m in members {
            let line = self.line_of(&m, fallback);
            match m.k().as_str() {
                "field" => {
                    let ty = from_node(&m.node("type").unwrap());
                    self.note_keys(&ty, line);
                }
                "case" => {
                    for p in m.list("params") {
                        let ty = from_node(&p.node("type").unwrap());
                        self.note_keys(&ty, line);
                    }
                }
                "fn" => self.walk_fn(&m, line, false),
                "let" => {
                    if let Some(t) = m.node("type") {
                        self.note_keys(&from_node(&t), line);
                    }
                    if let Some(v) = m.node("value") {
                        let env = HashMap::new();
                        self.type_expr(&v, line, &env, None, true);
                    }
                }
                _ => {}
            }
        }
    }

    fn walk_fn(&mut self, n: &Node, line: usize, record_body: bool) {
        let mut env = HashMap::new();
        let gives = n.node("gives").map(|g| from_node(&g));
        if let Some(g) = &gives {
            self.note_keys(g, line);
        }
        for p in n.list("params") {
            let ty = from_node(&p.node("type").unwrap());
            self.note_keys(&ty, line);
            env.insert(p.str("name").unwrap_or_default(), ty);
        }
        let mut last: Option<Typed> = None;
        for st in n.list("body") {
            let sl = self.line_of(&st, line);
            if st.k() == "do" {
                if let Some(e) = st.node("expr") {
                    last = Some(self.type_expr(&e, sl, &env, gives.as_ref(), true));
                }
            } else {
                self.walk_stmt(&st, sl, &mut env);
            }
        }
        if record_body && self.body.is_none() {
            if let Some(t) = last {
                if !t.failed {
                    self.body = Some(show_ty(&t.ty));
                }
            }
        }
    }

    fn walk_let(&mut self, n: &Node, line: usize, env: &mut HashMap<String, Ty>) {
        if let Some(t) = n.node("type") {
            self.note_keys(&from_node(&t), line);
        }
        let ty = if let Some(v) = n.node("value") {
            self.type_expr(&v, line, env, None, true)
        } else {
            Typed {
                ty: Ty::Unknown,
                failed: false,
            }
        };
        if !ty.failed {
            env.insert(n.str("name").unwrap_or_default(), ty.ty);
        }
    }

    fn walk_stmt(&mut self, n: &Node, line: usize, env: &mut HashMap<String, Ty>) {
        match n.k().as_str() {
            "let" => self.walk_let(n, line, env),
            "do" => {
                if let Some(e) = n.node("expr") {
                    self.type_expr(&e, line, env, None, true);
                }
            }
            "blank" | "comment" => {}
            _ => {
                for (_, slot) in n.fields() {
                    match slot {
                        crate::node::Slot::Node(c) => self.walk_stmt(&c, line, env),
                        crate::node::Slot::List(xs) => {
                            for c in xs {
                                self.walk_stmt(&c, line, env);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn note_keys(&mut self, ty: &Ty, line: usize) {
        let mut stack = Vec::new();
        self.note_keys_rec(ty, line, &mut stack);
    }

    fn note_keys_rec(&mut self, ty: &Ty, line: usize, stack: &mut Vec<String>) {
        match ty {
            Ty::Map(k, v) => {
                self.note_key(k, line);
                self.note_keys_rec(k, line, stack);
                self.note_keys_rec(v, line, stack);
            }
            Ty::Set(t) => {
                self.note_key(t, line);
                self.note_keys_rec(t, line, stack);
            }
            Ty::List(t) | Ty::Maybe(t) => self.note_keys_rec(t, line, stack),
            Ty::Result(a, b) => {
                self.note_keys_rec(a, line, stack);
                self.note_keys_rec(b, line, stack);
            }
            Ty::Named(name) => {
                if stack.iter().any(|s| s == name) {
                    return;
                }
                let parts = self
                    .nominals
                    .get(name)
                    .map(|n| n.parts.clone())
                    .unwrap_or_default();
                stack.push(name.clone());
                for p in &parts {
                    self.note_keys_rec(p, line, stack);
                }
                stack.pop();
            }
            _ => {}
        }
    }

    fn note_key(&mut self, ty: &Ty, line: usize) {
        if self.contains_float(ty) {
            self.err(
                line,
                "JB2017",
                "a Map or Set key cannot contain a Float, because NaN would break lookup",
            );
        } else if self.contains_fun(ty) {
            self.err(
                line,
                "JB2003",
                "a function type is not Equatable, so it cannot be a Map or Set key",
            );
        }
    }

    fn contains_float(&self, ty: &Ty) -> bool {
        let mut stack = Vec::new();
        self.contains(ty, &mut stack, true)
    }

    fn contains_fun(&self, ty: &Ty) -> bool {
        let mut stack = Vec::new();
        self.contains(ty, &mut stack, false)
    }

    fn contains(&self, ty: &Ty, stack: &mut Vec<String>, float: bool) -> bool {
        match ty {
            Ty::Float => float,
            Ty::Fun => !float,
            Ty::List(t) | Ty::Set(t) | Ty::Maybe(t) => self.contains(t, stack, float),
            Ty::Map(k, v) | Ty::Result(k, v) => {
                self.contains(k, stack, float) || self.contains(v, stack, float)
            }
            Ty::Named(name) => {
                if stack.iter().any(|s| s == name) {
                    return false;
                }
                let Some(nom) = self.nominals.get(name) else {
                    return false;
                };
                let parts = nom.parts.clone();
                stack.push(name.clone());
                let hit = parts.iter().any(|p| self.contains(p, stack, float));
                stack.pop();
                hit
            }
            _ => false,
        }
    }

    fn type_expr(
        &mut self,
        n: &Node,
        line: usize,
        env: &HashMap<String, Ty>,
        gives: Option<&Ty>,
        record: bool,
    ) -> Typed {
        let fail = |this: &mut Cx, code: &str, message: &str| {
            if record {
                this.err(line, code, message);
            }
            Typed {
                ty: Ty::Unknown,
                failed: true,
            }
        };
        match n.k().as_str() {
            "int" => ok(Ty::Int),
            "float" => ok(Ty::Float),
            "bool" => ok(Ty::Bool),
            "nothing" => ok(Ty::Nothing),
            "text" => ok(Ty::Text),
            "name" => {
                let name = n.str("v").unwrap_or_default();
                if let Some(ty) = env.get(&name) {
                    ok(ty.clone())
                } else {
                    fail(self, "JB2005", &format!("unknown name {name}"))
                }
            }
            "not" => {
                let inner = self.type_expr(&n.node("x").unwrap(), line, env, gives, record);
                if inner.failed {
                    return failed();
                }
                if inner.ty != Ty::Bool {
                    return fail(
                        self,
                        "JB2016",
                        "`not` takes a Bool. there is no truthiness, and a failure is not false",
                    );
                }
                ok(Ty::Bool)
            }
            "neg" => {
                let inner = self.type_expr(&n.node("x").unwrap(), line, env, gives, record);
                if inner.failed {
                    return failed();
                }
                match inner.ty {
                    Ty::Int | Ty::Float => ok(inner.ty),
                    _ => fail(self, "JB2003", "unary `-` needs an Int or a Float"),
                }
            }
            "fail" => {
                let inner = self.type_expr(&n.node("x").unwrap(), line, env, gives, record);
                if inner.failed {
                    failed()
                } else {
                    ok(Ty::Never)
                }
            }
            "try" => {
                let inner = self.type_expr(&n.node("x").unwrap(), line, env, gives, record);
                if inner.failed {
                    return failed();
                }
                self.check_try(&inner.ty, gives, line, record)
            }
            "member" => self.type_member(n, line, record),
            "bin" => self.type_bin(n, line, env, gives, record),
            _ => ok(Ty::Unknown),
        }
    }

    fn type_member(&mut self, n: &Node, line: usize, record: bool) -> Typed {
        let obj = n.node("obj").unwrap();
        if obj.k() != "tref" {
            return ok(Ty::Unknown);
        }
        let en = obj.str("v").unwrap_or_default();
        let case = n.str("name").unwrap_or_default();
        let Some(nom) = self.nominals.get(&en) else {
            return ok(Ty::Unknown);
        };
        let found = nom.cases.iter().find(|c| c.name == case);
        match found {
            Some(c) if c.fields.is_empty() => ok(Ty::Named(en)),
            Some(_) => ok(Ty::Fun),
            None => {
                if record {
                    self.err(line, "JB2005", &format!("unknown case {case}"));
                }
                failed()
            }
        }
    }

    fn type_bin(
        &mut self,
        n: &Node,
        line: usize,
        env: &HashMap<String, Ty>,
        gives: Option<&Ty>,
        record: bool,
    ) -> Typed {
        let op = n.str("op").unwrap_or_default();
        let left = self.type_expr(&n.node("l").unwrap(), line, env, gives, record);
        let right = self.type_expr(&n.node("r").unwrap(), line, env, gives, record);
        let fail = |this: &mut Cx, code: &str, message: &str| {
            if record {
                this.err(line, code, message);
            }
            failed()
        };
        match op.as_str() {
            "and" | "or" => {
                let word = op.as_str();
                if !left.failed && left.ty != Ty::Bool {
                    if record {
                        self.err(line, "JB2016", &format!("`{word}` takes Bool operands. there is no truthiness, and a failure is not false"));
                    }
                }
                if !right.failed && right.ty != Ty::Bool {
                    if record {
                        self.err(line, "JB2016", &format!("`{word}` takes Bool operands. there is no truthiness, and a failure is not false"));
                    }
                }
                if (!left.failed && left.ty != Ty::Bool)
                    || (!right.failed && right.ty != Ty::Bool)
                    || left.failed
                    || right.failed
                {
                    failed()
                } else {
                    ok(Ty::Bool)
                }
            }
            "orelse" => {
                if left.failed || right.failed {
                    return failed();
                }
                match orelse_ty(&left.ty, &right.ty) {
                    OrElse::Type(ty) => ok(ty),
                    OrElse::NotOr => fail(self, "JB2019", "`or else` needs an or-type on the left. a plain value is neither nothing nor a failure"),
                    OrElse::Mismatch => fail(self, "JB2020", "`or else` has no result type for these operands"),
                }
            }
            "eq" | "ne" => {
                if left.failed || right.failed {
                    return failed();
                }
                if eq_allowed(&left.ty, &right.ty) {
                    if self.contains_fun(&left.ty) {
                        return fail(self, "JB2003", "comparing a function value is not allowed");
                    }
                    ok(Ty::Bool)
                } else {
                    fail(self, "JB2003", "`is` needs two operands of the same type. there is no fuzzy equality and no conversion")
                }
            }
            "lt" | "le" | "gt" | "ge" => {
                if left.failed || right.failed {
                    return failed();
                }
                if left.ty != right.ty {
                    return fail(
                        self,
                        "JB2003",
                        "an ordered comparison needs two operands of the same type",
                    );
                }
                if self.comparable(&left.ty) {
                    ok(Ty::Bool)
                } else {
                    fail(self, "JB2003", "this type is not Comparable")
                }
            }
            "add" | "sub" | "mul" | "div" | "mod" => {
                if left.failed || right.failed {
                    return failed();
                }
                match (&left.ty, &right.ty) {
                    (Ty::Int, Ty::Int) => ok(Ty::Int),
                    (Ty::Float, Ty::Float) => ok(Ty::Float),
                    (Ty::Text, Ty::Text) if op == "add" => ok(Ty::Text),
                    _ => fail(self, "JB2003", "these operands do not have this operator"),
                }
            }
            _ => ok(Ty::Unknown),
        }
    }

    fn check_try(&mut self, operand: &Ty, gives: Option<&Ty>, line: usize, record: bool) -> Typed {
        let (success, empty_is_nothing, err_ty) = match operand {
            Ty::Maybe(t) => (t.as_ref().clone(), true, None),
            Ty::Result(t, e) => (t.as_ref().clone(), false, Some(e.as_ref().clone())),
            _ => {
                if record {
                    self.err(
                        line,
                        "JB2018",
                        "`try` needs an or-type. JB2007 is the enclosing `gives`, not this operand",
                    );
                }
                return failed();
            }
        };
        let matches = match (gives, empty_is_nothing, err_ty) {
            (Some(Ty::Maybe(_)), true, _) => true,
            (Some(Ty::Result(_, gerr)), false, Some(err)) => gerr.as_ref() == &err,
            _ => false,
        };
        if !matches {
            if record {
                self.err(
                    line,
                    "JB2007",
                    "`try` needs the enclosing function to give a matching or-type",
                );
            }
            return failed();
        }
        ok(success)
    }

    fn comparable(&self, ty: &Ty) -> bool {
        match ty {
            Ty::Int | Ty::Float | Ty::Text => true,
            Ty::Named(name) => self.nominals.get(name).is_some_and(|n| n.payload_less),
            _ => false,
        }
    }
}

fn ok(ty: Ty) -> Typed {
    Typed { ty, failed: false }
}

fn failed() -> Typed {
    Typed {
        ty: Ty::Unknown,
        failed: true,
    }
}

enum OrElse {
    Type(Ty),
    NotOr,
    Mismatch,
}

fn orelse_ty(left: &Ty, right: &Ty) -> OrElse {
    let (success, empty) = match left {
        Ty::Maybe(t) => (t.as_ref().clone(), None),
        Ty::Result(t, e) => (t.as_ref().clone(), Some(e.as_ref().clone())),
        _ => return OrElse::NotOr,
    };
    if right == &Ty::Never || right == &success {
        return OrElse::Type(success);
    }
    match (&empty, right) {
        (None, Ty::Maybe(u)) if u.as_ref() == &success => {
            OrElse::Type(Ty::Maybe(Box::new(success)))
        }
        (None, Ty::Result(u, e)) if u.as_ref() == &success => {
            OrElse::Type(Ty::Result(Box::new(success), e.clone()))
        }
        (Some(e), Ty::Result(u, e2)) if u.as_ref() == &success && e2.as_ref() == e => {
            OrElse::Type(Ty::Result(Box::new(success), Box::new(e.clone())))
        }
        _ => OrElse::Mismatch,
    }
}

fn eq_allowed(left: &Ty, right: &Ty) -> bool {
    if left == right {
        return !matches!(left, Ty::Fun);
    }
    matches!(
        (left, right),
        (Ty::Maybe(_), Ty::Nothing) | (Ty::Nothing, Ty::Maybe(_))
    )
}

fn from_node(n: &Node) -> Ty {
    match n.k().as_str() {
        "tname" => {
            let name = n.str("name").unwrap_or_default();
            let args = n.list("args");
            match name.as_str() {
                "Int" => Ty::Int,
                "Float" => Ty::Float,
                "Bool" => Ty::Bool,
                "Text" => Ty::Text,
                "Nothing" => Ty::Nothing,
                "Never" => Ty::Never,
                "List" if args.len() == 1 => Ty::List(Box::new(from_node(&args[0]))),
                "Map" if args.len() == 2 => {
                    Ty::Map(Box::new(from_node(&args[0])), Box::new(from_node(&args[1])))
                }
                "Set" if args.len() == 1 => Ty::Set(Box::new(from_node(&args[0]))),
                _ => Ty::Named(name),
            }
        }
        "tmaybe" => Ty::Maybe(Box::new(from_node(&n.node("of").unwrap()))),
        "tresult" => Ty::Result(
            Box::new(from_node(&n.node("ok").unwrap())),
            Box::new(from_node(&n.node("err").unwrap())),
        ),
        "tfn" => Ty::Fun,
        _ => Ty::Unknown,
    }
}

fn show_ty(ty: &Ty) -> String {
    match ty {
        Ty::Int => "Int".into(),
        Ty::Float => "Float".into(),
        Ty::Bool => "Bool".into(),
        Ty::Text => "Text".into(),
        Ty::Nothing => "Nothing".into(),
        Ty::Never => "Never".into(),
        Ty::Named(n) => n.clone(),
        Ty::List(t) => format!("List of {}", show_ty(t)),
        Ty::Map(k, v) => format!("Map of {} and {}", show_ty(k), show_ty(v)),
        Ty::Set(t) => format!("Set of {}", show_ty(t)),
        Ty::Maybe(t) => format!("{} or nothing", show_ty(t)),
        Ty::Result(a, b) => format!("{} or {}", show_ty(a), show_ty(b)),
        Ty::Fun => "function".into(),
        Ty::Unknown => "unknown".into(),
    }
}
