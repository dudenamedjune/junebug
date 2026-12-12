//! Type check a parsed module and lower it to typed IR.
//!
//! Inference solves `Map.empty` and lambdas from the surrounding call.
//! Lowering then builds SSA with block parameters. Checked integer ops stay
//! checked: constants are not folded into traps, and there is no unchecked op.

use crate::ir::{builtin_adapters, Block, BlockId, Func, Inst, Module, Op, Span, Term, Value};
use crate::ty::{self, entry_schema, fmt_ty, subst_params, Ty, TypeBody, TypeDef};
use crate::verify;
use jb_check::lex::{self, Kind, Tok};
use jb_check::node::Node;
use jb_check::{parse, print::Printer};
use serde_json::Value as Json;
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug)]
pub struct FrontError {
    pub stage: &'static str,
    pub code: String,
    pub message: String,
    pub line: u32,
    pub col: u32,
}

impl std::fmt::Display for FrontError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} {} line {}: {}",
            self.stage, self.code, self.line, self.message
        )
    }
}

pub struct Compiled {
    pub tokens: String,
    pub tree: String,
    pub types: String,
    pub module: Module,
}

pub fn lex_snapshot(src: &str) -> Result<String, FrontError> {
    let toks = lex::lex(src).map_err(|e| FrontError {
        stage: "lex",
        code: "JB0001".into(),
        message: e.msg,
        line: e.line as u32,
        col: e.col as u32,
    })?;
    Ok(render_tokens(&toks))
}

pub fn parse_snapshot(src: &str) -> Result<String, FrontError> {
    let tree = parse(src).map_err(parse_err)?;
    Ok(sorted_json(&tree.to_json()))
}

pub fn compile(src: &str, file: &str) -> Result<Compiled, FrontError> {
    let tokens = lex_snapshot(src)?;
    let tree_txt = parse_snapshot(src)?;
    let tree = parse(src).map_err(parse_err)?;
    if let Ok(ds) = jb_check::shadow::check(src, file) {
        if let Some(d) = ds.first() {
            return Err(diag_err("shadow", d));
        }
    }
    let mut cx = Cx::new(file, &tree);
    cx.infer()?;
    let module = cx.emit()?;
    verify::verify(&module).map_err(|e| FrontError {
        stage: "verify",
        code: "JB5000".into(),
        message: e.message,
        line: 1,
        col: 1,
    })?;
    Ok(Compiled {
        tokens,
        tree: tree_txt,
        types: cx.types_text(),
        module,
    })
}

fn parse_err(e: jb_check::ParseError) -> FrontError {
    FrontError {
        stage: "parse",
        code: e.code,
        message: e.msg,
        line: e.line as u32,
        col: e.col as u32,
    }
}

fn diag_err(stage: &'static str, d: &Json) -> FrontError {
    FrontError {
        stage,
        code: d["code"].as_str().unwrap_or("JB2012").into(),
        message: d["message"].as_str().unwrap_or("shadowed name").into(),
        line: d["line"].as_u64().unwrap_or(1) as u32,
        col: d["col"].as_u64().unwrap_or(1) as u32,
    }
}

fn render_tokens(toks: &[Tok]) -> String {
    let mut out = String::new();
    for t in toks {
        let kind = match t.kind {
            Kind::Lit => "Lit",
            Kind::LName => "LName",
            Kind::UName => "UName",
            Kind::Int => "Int",
            Kind::Float => "Float",
            Kind::Text => "Text",
            Kind::TextHead => "TextHead",
            Kind::TextMid => "TextMid",
            Kind::TextTail => "TextTail",
            Kind::Comment => "Comment",
            Kind::Newline => "Newline",
            Kind::Indent => "Indent",
            Kind::Dedent => "Dedent",
            Kind::Blank => "Blank",
        };
        out.push_str(&format!(
            "{}:{} {} {}\n",
            t.line,
            t.col,
            kind,
            quote_tok(&t.value)
        ));
    }
    out
}

fn quote_tok(s: &str) -> String {
    format!("{s:?}")
}

fn sorted_json(v: &Json) -> String {
    fn sort(v: &Json) -> Json {
        match v {
            Json::Array(xs) => Json::Array(xs.iter().map(sort).collect()),
            Json::Object(map) => {
                let mut keys: Vec<_> = map.keys().cloned().collect();
                keys.sort();
                let mut out = serde_json::Map::new();
                for k in keys {
                    out.insert(k.clone(), sort(&map[&k]));
                }
                Json::Object(out)
            }
            other => other.clone(),
        }
    }
    serde_json::to_string_pretty(&sort(v)).unwrap_or_else(|_| "{}".into()) + "\n"
}

#[derive(Clone)]
struct Env {
    bindings: Vec<(String, Ty)>,
}

impl Env {
    fn new() -> Self {
        Env { bindings: vec![] }
    }
    fn get(&self, name: &str) -> Option<Ty> {
        self.bindings
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, t)| t.clone())
    }
    fn insert(&mut self, name: impl Into<String>, ty: Ty) {
        self.bindings.push((name.into(), ty));
    }
    fn shadow(&self, name: &str) -> bool {
        self.bindings.iter().any(|(n, _)| n == name)
    }
}

struct Store {
    bound: Vec<Option<Ty>>,
}

impl Store {
    fn fresh(&mut self) -> Ty {
        let id = self.bound.len() as u32;
        self.bound.push(None);
        Ty::Var(id)
    }

    fn resolve(&mut self, ty: &Ty) -> Ty {
        match ty {
            Ty::Var(id) => {
                let idx = *id as usize;
                if let Some(inner) = self.bound.get(idx).and_then(|t| t.clone()) {
                    let resolved = self.resolve(&inner);
                    self.bound[idx] = Some(resolved.clone());
                    resolved
                } else {
                    Ty::Var(*id)
                }
            }
            Ty::List(t) => Ty::list(self.resolve(t)),
            Ty::Set(t) => Ty::set(self.resolve(t)),
            Ty::Map(k, v) => Ty::map(self.resolve(k), self.resolve(v)),
            Ty::Or { ok, fail } => Ty::Or {
                ok: Box::new(self.resolve(ok)),
                fail: fail.as_ref().map(|e| Box::new(self.resolve(e))),
            },
            Ty::Named { name, args } => {
                Ty::named(name.clone(), args.iter().map(|a| self.resolve(a)).collect())
            }
            Ty::Func { params, ret } => Ty::func(
                params.iter().map(|p| self.resolve(p)).collect(),
                self.resolve(ret),
            ),
            other => other.clone(),
        }
    }

    fn unify(&mut self, a: &Ty, b: &Ty) -> Result<(), String> {
        let a = self.resolve(a);
        let b = self.resolve(b);
        if a == b {
            return Ok(());
        }
        match (&a, &b) {
            (Ty::Var(i), _) => self.bind(*i, b),
            (_, Ty::Var(i)) => self.bind(*i, a),
            (Ty::List(x), Ty::List(y)) | (Ty::Set(x), Ty::Set(y)) => self.unify(x, y),
            (Ty::Map(k1, v1), Ty::Map(k2, v2)) => {
                self.unify(k1, k2)?;
                self.unify(v1, v2)
            }
            (Ty::Or { ok: x, fail: fx }, Ty::Or { ok: y, fail: fy }) => {
                self.unify(x, y)?;
                match (fx, fy) {
                    (None, None) => Ok(()),
                    (Some(p), Some(q)) => self.unify(p, q),
                    _ => Err(format!("cannot unify {} and {}", fmt_ty(&a), fmt_ty(&b))),
                }
            }
            (Ty::Named { name: n1, args: a1 }, Ty::Named { name: n2, args: a2 })
                if n1 == n2 && a1.len() == a2.len() =>
            {
                for (x, y) in a1.iter().zip(a2.iter()) {
                    self.unify(x, y)?;
                }
                Ok(())
            }
            (
                Ty::Func {
                    params: p1,
                    ret: r1,
                },
                Ty::Func {
                    params: p2,
                    ret: r2,
                },
            ) if p1.len() == p2.len() => {
                for (x, y) in p1.iter().zip(p2.iter()) {
                    self.unify(x, y)?;
                }
                self.unify(r1, r2)
            }
            _ => Err(format!("cannot unify {} and {}", fmt_ty(&a), fmt_ty(&b))),
        }
    }

    fn expect_ty(&mut self, got: &Ty, expected: &Ty) -> Result<(), String> {
        let got = self.resolve(got);
        if matches!(got, Ty::Never) {
            return Ok(());
        }
        self.unify(&got, expected)
    }

    fn bind(&mut self, id: u32, ty: Ty) -> Result<(), String> {
        if let Ty::Var(other) = &ty {
            if *other == id {
                return Ok(());
            }
        }
        if self.occurs(id, &ty, 0) {
            return Err("this type refers to itself".into());
        }
        self.bound[id as usize] = Some(ty);
        Ok(())
    }

    fn occurs(&self, id: u32, ty: &Ty, depth: u32) -> bool {
        if depth > 64 {
            return true;
        }
        match ty {
            Ty::Var(v) => {
                if *v == id {
                    return true;
                }
                if let Some(inner) = self.bound.get(*v as usize).and_then(|t| t.as_ref()) {
                    return self.occurs(id, inner, depth + 1);
                }
                false
            }
            Ty::List(t) | Ty::Set(t) => self.occurs(id, t, depth + 1),
            Ty::Map(k, v) => self.occurs(id, k, depth + 1) || self.occurs(id, v, depth + 1),
            Ty::Or { ok, fail } => {
                self.occurs(id, ok, depth + 1)
                    || fail.as_ref().is_some_and(|e| self.occurs(id, e, depth + 1))
            }
            Ty::Named { args, .. } => args.iter().any(|a| self.occurs(id, a, depth + 1)),
            Ty::Func { params, ret } => {
                params.iter().any(|p| self.occurs(id, p, depth + 1))
                    || self.occurs(id, ret, depth + 1)
            }
            _ => false,
        }
    }

    fn has_var(ty: &Ty) -> bool {
        match ty {
            Ty::Var(_) => true,
            Ty::List(t) | Ty::Set(t) => Self::has_var(t),
            Ty::Map(k, v) => Self::has_var(k) || Self::has_var(v),
            Ty::Or { ok, fail } => {
                Self::has_var(ok) || fail.as_ref().is_some_and(|e| Self::has_var(e))
            }
            Ty::Named { args, .. } => args.iter().any(Self::has_var),
            Ty::Func { params, ret } => params.iter().any(Self::has_var) || Self::has_var(ret),
            _ => false,
        }
    }
}

#[derive(Clone)]
struct Derived {
    name: String,
    ty: Ty,
    expr: Node,
    line: u32,
}

#[derive(Clone)]
struct Method {
    name: String,
    params: Vec<(String, Ty)>,
    ret: Ty,
    type_params: Vec<String>,
    body: Vec<Node>,
    line: u32,
}

#[derive(Clone)]
struct Nom {
    def: TypeDef,
    derived: Vec<Derived>,
    methods: Vec<Method>,
    /// Protocols this nominal type declares (`type Circle: Shape`).
    conforms: Vec<String>,
}

#[derive(Clone)]
struct ProtoDef {
    fields: Vec<(String, Ty)>,
    methods: Vec<Method>,
    line: u32,
}

#[derive(Clone)]
struct Dispatch {
    proto: String,
    name: String,
    ret: Ty,
    extra: Vec<(String, Ty)>,
    line: u32,
}

#[derive(Clone)]
struct FnItem {
    name: String,
    type_params: Vec<String>,
    params: Vec<(String, Ty)>,
    ret: Ty,
    body: Vec<Node>,
    derived: Option<Node>,
    owner: Option<String>,
    locals: Vec<(String, Ty)>,
    line: u32,
    is_let: bool,
}

#[derive(Clone)]
struct Lam {
    ptr: usize,
    name: String,
    params: Vec<(String, Ty)>,
    captures: Vec<(String, Ty)>,
    ret: Ty,
    body: Node,
    owner: String,
    line: u32,
}

struct Cx {
    file: String,
    root: Node,
    spans: HashMap<usize, u32>,
    store: Store,
    noms: BTreeMap<String, Nom>,
    type_order: Vec<String>,
    fns: Vec<FnItem>,
    lams: Vec<Lam>,
    expr_ty: HashMap<usize, Ty>,
    dump: Vec<String>,
    used_entry: bool,
    user_entry: bool,
    used_indexed: bool,
    /// While type bodies are collected, a nominal name may refer to a type
    /// declared later in the file, including the type being defined.
    forward_types: bool,
    protos: BTreeMap<String, ProtoDef>,
    dispatches: Vec<Dispatch>,
    current_fn: String,
    fn_ret: Ty,
    cur_fn: usize,
}

impl Cx {
    fn new(file: &str, tree: &Node) -> Self {
        let mut printer = Printer::new();
        let _ = printer.module(tree);
        let spans = printer
            .spans
            .into_iter()
            .map(|(k, (line, _, _))| (k, line as u32))
            .collect();
        let mut cx = Cx {
            file: file.to_string(),
            root: tree.clone(),
            spans,
            store: Store { bound: vec![] },
            noms: BTreeMap::new(),
            type_order: vec![],
            fns: vec![],
            lams: vec![],
            expr_ty: HashMap::new(),
            dump: vec![],
            used_entry: false,
            user_entry: false,
            used_indexed: false,
            forward_types: false,
            protos: BTreeMap::new(),
            dispatches: Vec::new(),
            current_fn: String::new(),
            fn_ret: Ty::Nothing,
            cur_fn: 0,
        };
        cx.install_builtins();
        cx
    }

    fn install_builtins(&mut self) {
        for def in ty::adapter_schema() {
            self.noms.insert(
                def.name.clone(),
                Nom {
                    def,
                    derived: vec![],
                    methods: vec![],
                    conforms: vec![],
                },
            );
        }
        let entry = entry_schema();
        self.noms.insert(
            entry.name.clone(),
            Nom {
                def: entry,
                derived: vec![],
                methods: vec![],
                conforms: vec![],
            },
        );
        let indexed = ty::indexed_schema();
        self.noms.insert(
            indexed.name.clone(),
            Nom {
                def: indexed,
                derived: vec![],
                methods: vec![],
                conforms: vec![],
            },
        );
    }

    fn err(&self, code: &str, message: impl Into<String>, line: u32) -> FrontError {
        FrontError {
            stage: "types",
            code: code.into(),
            message: message.into(),
            line,
            col: 1,
        }
    }

    fn line_of(&self, n: &Node, fallback: u32) -> u32 {
        self.spans.get(&n.ptr()).copied().unwrap_or(fallback)
    }
}

include!("lower_impl.rs");
include!("lower_gap.rs");
