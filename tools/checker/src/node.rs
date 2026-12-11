//! Syntax tree nodes. Identity is the Rc address, the same role as Python's `id`.
use serde_json::{Map, Value as Json};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone)]
pub struct Node(Rc<RefCell<Inner>>);

struct Inner {
    fields: Vec<(String, Slot)>,
}

#[derive(Clone)]
pub enum Slot {
    Node(Node),
    List(Vec<Node>),
    Strs(Vec<String>),
    Str(String),
    Int(i64),
    Bool(bool),
    Float(String),
}

impl Node {
    pub fn new(k: &str) -> Self {
        let n = Node(Rc::new(RefCell::new(Inner { fields: vec![] })));
        n.set("k", Slot::Str(k.to_string()));
        n
    }

    pub fn bare_new() -> Self {
        Node(Rc::new(RefCell::new(Inner { fields: vec![] })))
    }

    pub fn ptr(&self) -> usize {
        Rc::as_ptr(&self.0) as usize
    }

    pub fn k(&self) -> String {
        self.str("k").unwrap_or_default()
    }

    pub fn set(&self, key: &str, slot: Slot) {
        let mut inner = self.0.borrow_mut();
        if let Some(pair) = inner.fields.iter_mut().find(|(k, _)| k == key) {
            pair.1 = slot;
        } else {
            inner.fields.push((key.to_string(), slot));
        }
    }

    pub fn has(&self, key: &str) -> bool {
        self.0.borrow().fields.iter().any(|(k, _)| k == key)
    }

    pub fn str(&self, key: &str) -> Option<String> {
        match self.slot(key) {
            Some(Slot::Str(s)) => Some(s),
            _ => None,
        }
    }

    pub fn int(&self, key: &str) -> Option<i64> {
        match self.slot(key) {
            Some(Slot::Int(n)) => Some(n),
            _ => None,
        }
    }

    pub fn bool(&self, key: &str) -> Option<bool> {
        match self.slot(key) {
            Some(Slot::Bool(b)) => Some(b),
            _ => None,
        }
    }

    pub fn float(&self, key: &str) -> Option<String> {
        match self.slot(key) {
            Some(Slot::Float(s)) => Some(s),
            _ => None,
        }
    }

    pub fn node(&self, key: &str) -> Option<Node> {
        match self.slot(key) {
            Some(Slot::Node(n)) => Some(n),
            _ => None,
        }
    }

    pub fn list(&self, key: &str) -> Vec<Node> {
        match self.slot(key) {
            Some(Slot::List(xs)) => xs,
            _ => vec![],
        }
    }

    pub fn strs(&self, key: &str) -> Vec<String> {
        match self.slot(key) {
            Some(Slot::Strs(xs)) => xs,
            _ => vec![],
        }
    }

    fn slot(&self, key: &str) -> Option<Slot> {
        self.0
            .borrow()
            .fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, s)| s.clone())
    }

    pub fn fields(&self) -> Vec<(String, Slot)> {
        self.0.borrow().fields.clone()
    }

    pub fn to_json(&self) -> Json {
        let mut map = Map::new();
        for (k, slot) in self.fields() {
            if k.starts_with('_') {
                continue;
            }
            map.insert(k, slot_json(&slot));
        }
        Json::Object(map)
    }
}

fn node_json(n: &Node) -> Json {
    if n.k() == "_str" {
        Json::String(n.str("s").unwrap_or_default())
    } else {
        n.to_json()
    }
}

fn slot_json(slot: &Slot) -> Json {
    match slot {
        Slot::Node(n) => n.to_json(),
        Slot::List(xs) => Json::Array(xs.iter().map(node_json).collect()),
        Slot::Strs(xs) => Json::Array(xs.iter().cloned().map(Json::String).collect()),
        Slot::Str(s) => Json::String(s.clone()),
        Slot::Int(n) => Json::Number((*n).into()),
        Slot::Bool(b) => Json::Bool(*b),
        Slot::Float(s) => Json::String(s.clone()),
    }
}

pub fn s(v: impl Into<String>) -> Slot {
    Slot::Str(v.into())
}
pub fn n(v: Node) -> Slot {
    Slot::Node(v)
}
pub fn ls(v: Vec<Node>) -> Slot {
    Slot::List(v)
}
pub fn ss(v: Vec<String>) -> Slot {
    Slot::Strs(v)
}
pub fn i(v: i64) -> Slot {
    Slot::Int(v)
}
pub fn b(v: bool) -> Slot {
    Slot::Bool(v)
}
pub fn fl(v: impl Into<String>) -> Slot {
    Slot::Float(v.into())
}

/// Deep equality, Python `==` on the dict tree. Ignores `_` keys.
pub fn eq(a: &Node, b: &Node) -> bool {
    let af: Vec<_> = a.fields().into_iter().filter(|(k, _)| !k.starts_with('_')).collect();
    let bf: Vec<_> = b.fields().into_iter().filter(|(k, _)| !k.starts_with('_')).collect();
    if af.len() != bf.len() {
        return false;
    }
    for ((ak, av), (bk, bv)) in af.iter().zip(bf.iter()) {
        if ak != bk || !slot_eq(av, bv) {
            return false;
        }
    }
    true
}

fn slot_eq(a: &Slot, b: &Slot) -> bool {
    match (a, b) {
        (Slot::Node(x), Slot::Node(y)) => eq(x, y),
        (Slot::List(x), Slot::List(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| eq(p, q)),
        (Slot::Strs(x), Slot::Strs(y)) => x == y,
        (Slot::Str(x), Slot::Str(y)) => x == y,
        (Slot::Int(x), Slot::Int(y)) => x == y,
        (Slot::Bool(x), Slot::Bool(y)) => x == y,
        (Slot::Float(x), Slot::Float(y)) => x == y,
        _ => false,
    }
}
