//! Value rules for the operators JCP-0004 makes total.
//! Integer paths check the corners before using a wrapping instruction.
//! Float paths are IEEE 754 binary64; `mod` truncates toward zero.

use std::collections::HashMap;

use crate::node::Node;
use crate::parse;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
    Enum { name: String, index: usize },
}

pub enum EvErr {
    Panic(&'static str),
    Bad(String),
}

pub fn int_div(a: i64, b: i64) -> Result<i64, &'static str> {
    if b == 0 {
        return Err("JB5003");
    }
    if a == i64::MIN && b == -1 {
        return Err("JB5001");
    }
    Ok(a / b)
}

pub fn int_mod(a: i64, b: i64) -> Result<i64, &'static str> {
    if b == 0 {
        return Err("JB5003");
    }
    // The truncating remainder is 0, which fits. The quotient does not.
    if a == i64::MIN && b == -1 {
        return Ok(0);
    }
    Ok(a % b)
}

pub fn int_neg(a: i64) -> Result<i64, &'static str> {
    if a == i64::MIN {
        return Err("JB5001");
    }
    Ok(-a)
}

pub fn int_add(a: i64, b: i64) -> Result<i64, &'static str> {
    a.checked_add(b).ok_or("JB5001")
}

pub fn int_sub(a: i64, b: i64) -> Result<i64, &'static str> {
    a.checked_sub(b).ok_or("JB5001")
}

pub fn int_mul(a: i64, b: i64) -> Result<i64, &'static str> {
    a.checked_mul(b).ok_or("JB5001")
}

pub fn fadd(a: f64, b: f64) -> f64 {
    a + b
}
pub fn fsub(a: f64, b: f64) -> f64 {
    a - b
}
pub fn fmul(a: f64, b: f64) -> f64 {
    a * b
}
pub fn fdiv(a: f64, b: f64) -> f64 {
    a / b
}
pub fn fneg(a: f64) -> f64 {
    -a
}

/// Truncating remainder. Sign follows the dividend. No panic: a zero divisor,
/// an infinite dividend, or a NaN produces NaN. An infinite divisor with a
/// finite dividend returns the dividend.
pub fn fmod_trunc(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() || b == 0.0 || a.is_infinite() {
        return f64::NAN;
    }
    if b.is_infinite() {
        return a;
    }
    let q = fdiv(a, b).trunc();
    fsub(a, fmul(b, q))
}

pub fn fcmp(op: &str, a: f64, b: f64) -> bool {
    if a.is_nan() || b.is_nan() {
        return false;
    }
    match op {
        "lt" => a < b,
        "le" => a <= b,
        "gt" => a > b,
        "ge" => a >= b,
        _ => false,
    }
}

pub fn show_f(v: f64) -> String {
    if v.is_nan() {
        return "nan".into();
    }
    if v.is_infinite() {
        return if v.is_sign_positive() {
            "inf".into()
        } else {
            "-inf".into()
        };
    }
    if v == 0.0 {
        return if v.is_sign_negative() {
            "-0.0".into()
        } else {
            "0.0".into()
        };
    }
    let mut s = format!("{v}");
    if !s.contains('.') && !s.contains('e') && !s.contains('E') {
        s.push_str(".0");
    }
    s
}

pub fn show(v: &Value) -> String {
    match v {
        Value::Int(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Float(f) => show_f(*f),
        Value::Enum { name, index } => format!("{name}#{index}"),
    }
}

/// `and` skips the right operand when the left is false.
pub fn bool_and(left: bool, right: impl FnOnce() -> bool) -> (bool, bool) {
    if !left {
        (false, false)
    } else {
        (right(), true)
    }
}

/// `or` skips the right operand when the left is true.
pub fn bool_or(left: bool, right: impl FnOnce() -> bool) -> (bool, bool) {
    if left {
        (true, false)
    } else {
        (right(), true)
    }
}

/// Success (`Some`) skips the right operand and stays unwrapped.
/// Empty (`None`) evaluates the right operand.
pub fn or_else_int(left: Option<i64>, right: impl FnOnce() -> i64) -> (i64, bool) {
    match left {
        Some(v) => (v, false),
        None => (right(), true),
    }
}

#[derive(Clone, Debug)]
pub struct Assoc {
    pairs: Vec<(String, String)>,
}

impl Assoc {
    pub fn new() -> Self {
        Self { pairs: Vec::new() }
    }

    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        if let Some(pair) = self.pairs.iter_mut().find(|p| p.0 == key) {
            pair.1 = value;
        } else {
            self.pairs.push((key, value));
        }
    }

    pub fn remove(&mut self, key: &str) {
        self.pairs.retain(|p| p.0 != key);
    }

    pub fn keys(&self) -> Vec<&str> {
        self.pairs.iter().map(|p| p.0.as_str()).collect()
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.pairs.iter().find(|p| p.0 == key).map(|p| p.1.as_str())
    }

    /// `is` compares the entry set. Insertion order is not part of it.
    pub fn eq_entries(&self, other: &Assoc) -> bool {
        if self.pairs.len() != other.pairs.len() {
            return false;
        }
        self.pairs
            .iter()
            .all(|p| other.pairs.iter().any(|q| p == q))
    }
}

#[derive(Clone, Debug)]
pub struct Bag {
    items: Vec<String>,
}

impl Bag {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn add(&mut self, item: impl Into<String>) {
        let item = item.into();
        if !self.items.iter().any(|s| s == &item) {
            self.items.push(item);
        }
    }

    pub fn remove(&mut self, item: &str) {
        self.items.retain(|s| s != item);
    }

    pub fn items(&self) -> Vec<&str> {
        self.items.iter().map(String::as_str).collect()
    }

    pub fn eq_items(&self, other: &Bag) -> bool {
        if self.items.len() != other.items.len() {
            return false;
        }
        self.items
            .iter()
            .all(|s| other.items.iter().any(|t| s == t))
    }
}

pub fn enum_cmp(order: &[String], op: &str, left: &str, right: &str) -> Result<bool, String> {
    let li = order
        .iter()
        .position(|c| c == left)
        .ok_or_else(|| format!("unknown case {left}"))?;
    let ri = order
        .iter()
        .position(|c| c == right)
        .ok_or_else(|| format!("unknown case {right}"))?;
    // First declared case is index 0, the lowest.
    Ok(match op {
        "lt" => li < ri,
        "le" => li <= ri,
        "gt" => li > ri,
        "ge" => li >= ri,
        "eq" => li == ri,
        "ne" => li != ri,
        other => return Err(format!("unknown op {other}")),
    })
}

pub fn identity_grid() -> (usize, usize) {
    let samples = [
        0,
        1,
        -1,
        2,
        -2,
        3,
        -3,
        5,
        -5,
        7,
        -7,
        9,
        -9,
        100,
        -100,
        i64::MAX,
        i64::MIN,
        i64::MAX / 2,
        i64::MIN / 2,
    ];
    let mut checked = 0usize;
    let mut bad = 0usize;
    for a in samples {
        for b in samples {
            match (int_div(a, b), int_mod(a, b)) {
                (Ok(q), Ok(r)) => match int_mul(q, b).and_then(|p| int_add(p, r)) {
                    Ok(sum) if sum == a => checked += 1,
                    Ok(_) => bad += 1,
                    Err(_) => {}
                },
                (Err("JB5001"), Ok(0)) if a == i64::MIN && b == -1 => {}
                (Err("JB5003"), Err("JB5003")) => {}
                _ => bad += 1,
            }
        }
    }
    (checked, bad)
}

struct EvEnv<'a> {
    names: &'a HashMap<String, Value>,
    enums: &'a HashMap<String, Vec<String>>,
}

pub fn eval_snippet(expr: &str) -> Result<Result<Value, &'static str>, String> {
    let src = format!("to probe()\n  {expr}\n");
    let tree = parse(&src).map_err(|e| e.msg)?;
    let body = fn_body(&tree, "probe").ok_or("snippet has no body")?;
    let mut names = HashMap::new();
    names.insert("min".into(), Value::Int(i64::MIN));
    names.insert("max".into(), Value::Int(i64::MAX));
    let enums = HashMap::new();
    let env = EvEnv {
        names: &names,
        enums: &enums,
    };
    match eval_expr(&body, &env) {
        Ok(v) => Ok(Ok(v)),
        Err(EvErr::Panic(c)) => Ok(Err(c)),
        Err(EvErr::Bad(m)) => Err(m),
    }
}

pub fn eval_program(src: &str) -> Result<Result<Value, &'static str>, String> {
    let tree = parse(src).map_err(|e| e.msg)?;
    let enums = enum_order(&tree);
    let body = first_fn_body(&tree).ok_or("program has no function body")?;
    let names = HashMap::new();
    let env = EvEnv {
        names: &names,
        enums: &enums,
    };
    match eval_expr(&body, &env) {
        Ok(v) => Ok(Ok(v)),
        Err(EvErr::Panic(c)) => Ok(Err(c)),
        Err(EvErr::Bad(m)) => Err(m),
    }
}

fn enum_order(module: &Node) -> HashMap<String, Vec<String>> {
    let mut out = HashMap::new();
    for item in module.list("items") {
        if item.k() == "enum" {
            let name = item.str("name").unwrap_or_default();
            let cases = item
                .list("cases")
                .into_iter()
                .filter(|c| c.k() == "case")
                .map(|c| c.str("name").unwrap_or_default())
                .collect();
            out.insert(name, cases);
        }
    }
    out
}

fn fn_body(module: &Node, name: &str) -> Option<Node> {
    for item in module.list("items") {
        if item.k() == "fn" && item.str("name").as_deref() == Some(name) {
            return last_do(&item.list("body"));
        }
    }
    None
}

fn first_fn_body(module: &Node) -> Option<Node> {
    for item in module.list("items") {
        if item.k() == "fn" {
            return last_do(&item.list("body"));
        }
    }
    None
}

fn last_do(body: &[Node]) -> Option<Node> {
    body.iter()
        .rev()
        .find(|s| s.k() == "do")
        .and_then(|s| s.node("expr"))
}

fn eval_expr(n: &Node, env: &EvEnv) -> Result<Value, EvErr> {
    match n.k().as_str() {
        "int" => Ok(Value::Int(n.int("v").unwrap_or(0))),
        "float" => {
            let text = n.float("v").unwrap_or_else(|| "0.0".into());
            let v: f64 = text.parse().unwrap_or(f64::NAN);
            Ok(Value::Float(v))
        }
        "bool" => Ok(Value::Bool(n.bool("v").unwrap_or(false))),
        "name" => {
            let name = n.str("v").unwrap_or_default();
            env.names
                .get(&name)
                .cloned()
                .ok_or_else(|| EvErr::Bad(format!("unknown name {name}")))
        }
        "neg" => {
            let v = eval_expr(&n.node("x").unwrap(), env)?;
            match v {
                Value::Int(a) => int_neg(a).map(Value::Int).map_err(EvErr::Panic),
                Value::Float(a) => Ok(Value::Float(fneg(a))),
                _ => Err(EvErr::Bad("unary minus needs Int or Float".into())),
            }
        }
        "not" => match eval_expr(&n.node("x").unwrap(), env)? {
            Value::Bool(b) => Ok(Value::Bool(!b)),
            _ => Err(EvErr::Bad("not needs Bool".into())),
        },
        "member" => eval_member(n, env),
        "bin" => eval_bin(n, env),
        other => Err(EvErr::Bad(format!("cannot evaluate {other}"))),
    }
}

fn eval_member(n: &Node, env: &EvEnv) -> Result<Value, EvErr> {
    let obj = n.node("obj").unwrap();
    if obj.k() != "tref" {
        return Err(EvErr::Bad("member is not an enum case".into()));
    }
    let en = obj.str("v").unwrap_or_default();
    let case = n.str("name").unwrap_or_default();
    let order = env
        .enums
        .get(&en)
        .ok_or_else(|| EvErr::Bad(format!("unknown enum {en}")))?;
    let index = order
        .iter()
        .position(|c| c == &case)
        .ok_or_else(|| EvErr::Bad(format!("unknown case {case}")))?;
    Ok(Value::Enum { name: en, index })
}

fn eval_bin(n: &Node, env: &EvEnv) -> Result<Value, EvErr> {
    let op = n.str("op").unwrap_or_default();
    if op == "and" || op == "or" {
        return eval_logic(&op, &n.node("l").unwrap(), &n.node("r").unwrap(), env);
    }
    let left = eval_expr(&n.node("l").unwrap(), env)?;
    let right = eval_expr(&n.node("r").unwrap(), env)?;
    match (op.as_str(), left, right) {
        ("add", Value::Int(a), Value::Int(b)) => {
            int_add(a, b).map(Value::Int).map_err(EvErr::Panic)
        }
        ("sub", Value::Int(a), Value::Int(b)) => {
            int_sub(a, b).map(Value::Int).map_err(EvErr::Panic)
        }
        ("mul", Value::Int(a), Value::Int(b)) => {
            int_mul(a, b).map(Value::Int).map_err(EvErr::Panic)
        }
        ("div", Value::Int(a), Value::Int(b)) => {
            int_div(a, b).map(Value::Int).map_err(EvErr::Panic)
        }
        ("mod", Value::Int(a), Value::Int(b)) => {
            int_mod(a, b).map(Value::Int).map_err(EvErr::Panic)
        }
        ("add", Value::Float(a), Value::Float(b)) => Ok(Value::Float(fadd(a, b))),
        ("sub", Value::Float(a), Value::Float(b)) => Ok(Value::Float(fsub(a, b))),
        ("mul", Value::Float(a), Value::Float(b)) => Ok(Value::Float(fmul(a, b))),
        ("div", Value::Float(a), Value::Float(b)) => Ok(Value::Float(fdiv(a, b))),
        ("mod", Value::Float(a), Value::Float(b)) => Ok(Value::Float(fmod_trunc(a, b))),
        ("eq", a, b) => Ok(Value::Bool(same(&a, &b))),
        ("ne", a, b) => Ok(Value::Bool(!same(&a, &b))),
        (cmp, Value::Int(a), Value::Int(b)) => Ok(Value::Bool(icmp(cmp, a, b))),
        (cmp, Value::Float(a), Value::Float(b)) => Ok(Value::Bool(fcmp(cmp, a, b))),
        (
            cmp,
            Value::Enum {
                name: ln,
                index: li,
            },
            Value::Enum {
                name: rn,
                index: ri,
            },
        ) if ln == rn => Ok(Value::Bool(icmp(cmp, li as i64, ri as i64))),
        _ => Err(EvErr::Bad(format!("cannot apply {op}"))),
    }
}

fn eval_logic(op: &str, left: &Node, right: &Node, env: &EvEnv) -> Result<Value, EvErr> {
    let l = match eval_expr(left, env)? {
        Value::Bool(b) => b,
        _ => return Err(EvErr::Bad("logic needs Bool".into())),
    };
    let skip = (op == "and" && !l) || (op == "or" && l);
    if skip {
        return Ok(Value::Bool(l));
    }
    match eval_expr(right, env)? {
        Value::Bool(b) => Ok(Value::Bool(b)),
        _ => Err(EvErr::Bad("logic needs Bool".into())),
    }
}

fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x == y,
        (
            Value::Enum {
                name: ln,
                index: li,
            },
            Value::Enum {
                name: rn,
                index: ri,
            },
        ) => ln == rn && li == ri,
        _ => false,
    }
}

fn icmp(op: &str, a: i64, b: i64) -> bool {
    match op {
        "lt" => a < b,
        "le" => a <= b,
        "gt" => a > b,
        "ge" => a >= b,
        _ => false,
    }
}
