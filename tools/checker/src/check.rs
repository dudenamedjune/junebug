//! Profile rules and the JB2011 purity check. Same results as tools/check.py.
use crate::node::{self, eq, Node, Slot};
use crate::parse;
use crate::print::Printer;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

const BOUNDARY: &[&str] = &["fn", "lambda", "test"];
const EFFECT_FNS: &[&str] = &["print"];
const EFFECT_MODULES: &[&str] = &["io", "fs", "clock", "env", "process"];

pub const KNOWN_FACTS: &[&str] = &[
    "shadows-outer",
    "constructs-struct",
    "derived-from-sibling",
    "else-only-fails",
    "short-name",
    "untyped",
    "effectful",
    "gives-node",
];

#[derive(Clone)]
pub struct Rule {
    pub id: String,
    pub severity: String,
    pub pattern: String,
    pub because: String,
    pub fix: Option<String>,
    pub good: String,
    pub bad: String,
}

pub fn load_rules(path: &std::path::Path) -> Vec<Rule> {
    let text = std::fs::read_to_string(path).expect("profile");
    let value: toml::Value = toml::from_str(&text).expect("toml");
    value["rule"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| Rule {
            id: r["id"].as_str().unwrap().into(),
            severity: r["severity"].as_str().unwrap().into(),
            pattern: r["pattern"].as_str().unwrap().into(),
            because: r["because"].as_str().unwrap().into(),
            fix: r.get("fix").and_then(|v| v.as_str()).map(|s| s.to_string()),
            good: r["good"].as_str().unwrap_or("").into(),
            bad: r["bad"].as_str().unwrap_or("").into(),
        })
        .collect()
}

struct Hit {
    node: Node,
    kind: String,
    anc: Vec<(Node, String)>,
}

fn walk(root: &Node) -> Vec<Hit> {
    let mut out = Vec::new();
    fn rec(n: &Node, anc: &[(Node, String)], field: Option<&str>, out: &mut Vec<Hit>) {
        if n.k() == "_str" {
            return;
        }
        let kind = if n.has("k") {
            n.k()
        } else {
            match field {
                Some("args") => "arg".into(),
                Some("params") => "param".into(),
                Some("branches") => "branch".into(),
                Some("fields") => "field_arg".into(),
                Some("where") => "constraint".into(),
                _ => "?".into(),
            }
        };
        out.push(Hit { node: n.clone(), kind: kind.clone(), anc: anc.to_vec() });
        let mut next = anc.to_vec();
        next.push((n.clone(), kind));
        for (key, slot) in n.fields() {
            match slot {
                Slot::Node(child) => rec(&child, &next, Some(&key), out),
                Slot::List(xs) => {
                    for c in xs {
                        rec(&c, &next, Some(&key), out);
                    }
                }
                _ => {}
            }
        }
    }
    rec(root, &[], None, &mut out);
    out
}

fn gives_node(fn_node: &Node) -> bool {
    fn_node.node("gives").is_some_and(|g| g.k() == "tname" && g.str("name").as_deref() == Some("Node"))
}

fn is_literal(e: &Node) -> bool {
    match e.k().as_str() {
        "int" | "float" | "bool" | "nothing" | "list" => true,
        "text" => e.list("parts").iter().all(|p| p.k() == "_str"),
        _ => false,
    }
}

fn subexprs(e: &Node, out: &mut Vec<Node>) {
    out.push(e.clone());
    for (_, slot) in e.fields() {
        match slot {
            Slot::Node(n) if n.has("k") || n.k() != "_str" => {
                if n.k() != "_str" && (n.has("k") || n.node("value").is_some()) {
                    if n.has("k") {
                        subexprs(&n, out);
                    } else if let Some(v) = n.node("value") {
                        subexprs(&v, out);
                    }
                }
            }
            Slot::List(xs) => {
                for c in xs {
                    if c.k() == "_str" {
                        continue;
                    }
                    if c.has("k") {
                        subexprs(&c, out);
                    } else if let Some(v) = c.node("value") {
                        subexprs(&v, out);
                    }
                }
            }
            _ => {}
        }
    }
}

fn scope_facts(module: &Node) -> HashSet<usize> {
    fn blk(stmts: &[Node], outer: &HashMap<String, String>, hits: &mut HashSet<usize>) {
        let mut local = HashSet::new();
        for s in stmts {
            let k = s.k();
            if k == "let" {
                let name = s.str("name").unwrap_or_default();
                if outer.contains_key(&name) && !local.contains(&name) {
                    hits.insert(s.ptr());
                }
                local.insert(name);
            }
            let mut inner = outer.clone();
            for n in &local {
                inner.insert(n.clone(), "let".into());
            }
            if k == "for" {
                let mut i2 = inner.clone();
                i2.insert(s.str("var").unwrap_or_default(), "for".into());
                blk(&s.list("body"), &i2, hits);
            } else if k == "if" || (k == "do" && s.node("expr").is_some_and(|e| e.k() == "if")) {
                let e = if k == "if" { s.clone() } else { s.node("expr").unwrap() };
                for b in e.list("branches") {
                    blk(&b.list("body"), &inner, hits);
                }
                if e.has("else") {
                    blk(&e.list("else"), &inner, hits);
                }
            } else if k == "match" {
                for a in s.list("arms") {
                    if a.k() == "arm" && a.has("block") {
                        let mut i2 = inner.clone();
                        for b in a.node("pattern").map(|p| p.strs("binders")).unwrap_or_default() {
                            i2.insert(b, "pattern".into());
                        }
                        blk(&a.list("block"), &i2, hits);
                    }
                }
            }
        }
    }
    fn fun(f: &Node, hits: &mut HashSet<usize>) {
        let mut params = HashMap::new();
        for p in f.list("params") {
            params.insert(p.str("name").unwrap_or_default(), "param".into());
        }
        if f.has("body") {
            blk(&f.list("body"), &params, hits);
        }
    }
    let mut hits = HashSet::new();
    for it in module.list("items") {
        match it.k().as_str() {
            "fn" => fun(&it, &mut hits),
            "test" => blk(&it.list("body"), &HashMap::new(), &mut hits),
            "struct" | "protocol" => {
                for m in it.list("members") {
                    if m.k() == "fn" {
                        fun(&m, &mut hits);
                    }
                }
            }
            _ => {}
        }
    }
    hits
}

fn facts(module: &Node) -> HashMap<usize, HashSet<String>> {
    let mut f: HashMap<usize, HashSet<String>> = HashMap::new();
    let mut add = |n: &Node, fact: &str| {
        f.entry(n.ptr()).or_default().insert(fact.into());
    };
    let structs: HashMap<String, Node> = module
        .list("items")
        .into_iter()
        .filter(|it| it.k() == "struct")
        .map(|it| (it.str("name").unwrap_or_default(), it))
        .collect();
    for hit in walk(module) {
        let n = &hit.node;
        let kind = &hit.kind;
        if kind == "call" && n.node("fn").is_some_and(|fn_| fn_.k() == "tref" && structs.contains_key(&fn_.str("v").unwrap_or_default())) {
            add(n, "constructs-struct");
            let args = n.list("args");
            let vals: Vec<(Option<String>, Node)> = args.iter().map(|a| (a.str("label"), a.node("value").unwrap())).collect();
            for a in &args {
                for (lbl, v) in &vals {
                    if lbl == &a.str("label") || is_literal(v) {
                        continue;
                    }
                    let mut subs = Vec::new();
                    if let Some(val) = a.node("value") {
                        subexprs(&val, &mut subs);
                        if subs.iter().any(|sub| eq(sub, v)) && !eq(&val, v) {
                            add(a, "derived-from-sibling");
                            if !a.has("_from") {
                                if let Some(lbl) = lbl {
                                    a.set("_from", node::s(lbl.clone()));
                                }
                            }
                        }
                    }
                }
            }
        }
        if kind == "call" {
            if let Some(callee) = n.node("fn") {
                let effect = (callee.k() == "name" && EFFECT_FNS.contains(&callee.str("v").unwrap_or_default().as_str()))
                    || (callee.k() == "member"
                        && callee.node("obj").is_some_and(|o| o.k() == "name")
                        && EFFECT_MODULES.contains(&callee.node("obj").unwrap().str("v").unwrap_or_default().as_str()));
                if effect {
                    add(n, "effectful");
                }
            }
        }
        if kind == "if" && n.list("branches").len() == 1 && n.has("else") {
            let sides = [n.list("branches")[0].list("body"), n.list("else")];
            if sides.iter().any(|sd| {
                sd.len() == 1 && sd[0].k() == "do" && sd[0].node("expr").is_some_and(|e| e.k() == "fail")
            }) {
                add(n, "else-only-fails");
            }
        }
        let declared = if matches!(kind.as_str(), "let" | "fn" | "param" | "field") {
            n.str("name")
        } else if kind == "for" {
            n.str("var")
        } else {
            None
        };
        if declared.as_ref().is_some_and(|d| d.chars().count() <= 2) {
            add(n, "short-name");
        }
        if kind == "let" && !n.has("type") {
            add(n, "untyped");
        }
        if kind == "lambda" && n.strs("params").iter().any(|p| p.chars().count() <= 2) {
            add(n, "short-name");
        }
        if kind == "fn" && gives_node(n) {
            add(n, "gives-node");
        }
    }
    for id in scope_facts(module) {
        f.entry(id).or_default().insert("shadows-outer".into());
    }
    f
}

pub fn parse_query(q: &str) -> Result<(Vec<(String, Vec<String>)>, Vec<String>), String> {
    let toks: Vec<&str> = q.split_whitespace().collect();
    let mut steps = Vec::new();
    let mut axes = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        if i % 2 == 1 {
            if *t != ">" && *t != ">>" {
                return Err(format!("bad axis {t:?}"));
            }
            axes.push((*t).into());
        } else {
            let (name, facts) = match t.split_once(':') {
                Some((name, rest)) => (name, rest.split(':').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>()),
                None => (*t, vec![]),
            };
            if name != "*" && !name.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
                return Err(format!("bad step {t:?}"));
            }
            let unknown: Vec<_> = facts.iter().filter(|f| !KNOWN_FACTS.contains(&f.as_str())).cloned().collect();
            if !unknown.is_empty() {
                let mut u = unknown;
                u.sort();
                return Err(format!("JB3103 unknown fact(s) {u:?}; facts are a closed list (SPEC §13.4)"));
            }
            steps.push((name.to_string(), facts));
        }
    }
    Ok((steps, axes))
}

fn run_query(q: &str, module: &Node, facts: &HashMap<usize, HashSet<String>>) -> Vec<Hit> {
    let (steps, axes) = parse_query(q).expect("query");
    let step_ok = |n: &Node, kind: &str, st: &(String, Vec<String>)| {
        if st.0 != "*" && st.0 != kind {
            return false;
        }
        st.1.iter().all(|f| facts.get(&n.ptr()).is_some_and(|s| s.contains(f)))
    };
    let mut hits = Vec::new();
    for h in walk(module) {
        if h.kind == "do" && h.node.node("expr").is_some_and(|e| e.k() == "if") {
            continue;
        }
        if !step_ok(&h.node, &h.kind, steps.last().unwrap()) {
            continue;
        }
        let mut j = steps.len() as isize - 2;
        let mut pos = h.anc.len() as isize;
        let mut ok = true;
        while j >= 0 {
            let axis = &axes[j as usize];
            let mut found = false;
            let mut lo = pos - 1;
            while lo >= 0 {
                let (an, ak) = &h.anc[lo as usize];
                if BOUNDARY.contains(&ak.as_str()) && steps[j as usize].0 != *ak && axis == ">>" {
                    break;
                }
                if step_ok(an, ak, &steps[j as usize]) {
                    found = true;
                    pos = lo;
                    break;
                }
                if axis == ">" {
                    let parent = &h.anc[(pos - 1) as usize].0;
                    if ak != "do" && an.ptr() != parent.ptr() {
                        break;
                    }
                }
                lo -= 1;
            }
            if !found {
                ok = false;
                break;
            }
            j -= 1;
        }
        if ok {
            hits.push(h);
        }
    }
    hits
}

fn deep_clone(n: &Node) -> Node {
    let out = Node::bare_new();
    for (k, slot) in n.fields() {
        out.set(&k, clone_slot(&slot));
    }
    out
}

fn clone_slot(slot: &Slot) -> Slot {
    match slot {
        Slot::Node(n) => node::n(deep_clone(n)),
        Slot::List(xs) => node::ls(xs.iter().map(deep_clone).collect()),
        Slot::Strs(xs) => node::ss(xs.clone()),
        Slot::Str(s) => node::s(s.clone()),
        Slot::Int(v) => node::i(*v),
        Slot::Bool(v) => node::b(*v),
        Slot::Float(v) => node::fl(v.clone()),
    }
}

fn replace_eq(e: &Node, src: &Node, src_label: &str) -> Node {
    if eq(e, src) {
        let n = Node::new("name");
        n.set("v", node::s(src_label));
        return n;
    }
    let out = Node::bare_new();
    for (k, slot) in e.fields() {
        let slot = match slot {
            Slot::Node(n) => node::n(replace_eq(&n, src, src_label)),
            Slot::List(xs) => node::ls(xs.iter().map(|c| replace_eq(c, src, src_label)).collect()),
            other => other,
        };
        out.set(&k, slot);
    }
    out
}

fn swap_call(e: &Node, call: &Node, new_call: &Node) -> Node {
    if e.ptr() == call.ptr() {
        return deep_clone(new_call);
    }
    let out = Node::bare_new();
    for (k, slot) in e.fields() {
        let slot = match slot {
            Slot::Node(n) => node::n(swap_call(&n, call, new_call)),
            Slot::List(xs) => node::ls(xs.iter().map(|c| swap_call(c, call, new_call)).collect()),
            other => other,
        };
        out.set(&k, slot);
    }
    out
}

fn fix_flatten(n: &Node, anc: &[(Node, String)]) -> Option<(Vec<Node>, Vec<Node>)> {
    let outer = anc.iter().rev().find(|(_, k)| k == "if").map(|(a, _)| a)?;
    if outer.list("branches").len() != 1 || !outer.has("else") {
        return None;
    }
    let body = outer.list("branches")[0].list("body");
    let inner = if body.len() == 1 && body[0].k() == "do" && body[0].node("expr").is_some_and(|e| e.k() == "if") {
        body[0].node("expr")
    } else if body.len() == 1 && body[0].k() == "if" {
        Some(body[0].clone())
    } else {
        None
    }?;
    if inner.ptr() != n.ptr() || inner.list("branches").len() != 1 || !inner.has("else") {
        return None;
    }
    let a = outer.list("branches")[0].node("cond").unwrap();
    let b = inner.list("branches")[0].node("cond").unwrap();
    let cond = Node::new("bin");
    cond.set("op", node::s("and"));
    cond.set("l", node::n(a.clone()));
    cond.set("r", node::n(b));
    let br1 = Node::bare_new();
    br1.set("cond", node::n(cond));
    br1.set("body", node::ls(inner.list("branches")[0].list("body")));
    let br2 = Node::bare_new();
    br2.set("cond", node::n(a));
    br2.set("body", node::ls(inner.list("else")));
    let new = Node::new("if");
    new.set("branches", node::ls(vec![br1, br2]));
    new.set("else", node::ls(outer.list("else")));
    Some((vec![outer.clone()], vec![new]))
}

fn fix_reduce(n: &Node, anc: &[(Node, String)]) -> Option<(Vec<Node>, Vec<Node>)> {
    let loop_n = anc.iter().rev().find(|(_, k)| k == "for").map(|(a, _)| a)?;
    let owner = anc.iter().rev().find(|(a, _)| a.list("body").iter().any(|s| s.ptr() == loop_n.ptr())).map(|(a, _)| a)?;
    if loop_n.list("body").len() != 1 {
        return None;
    }
    let stmts = owner.list("body");
    let i = stmts.iter().position(|s| s.ptr() == loop_n.ptr())?;
    let name = n.str("name")?;
    let init = stmts[..i].iter().rev().find(|s| s.k() == "let" && s.str("name").as_deref() == Some(&name))?;
    let call = Node::new("call");
    let member = Node::new("member");
    member.set("obj", node::n(loop_n.node("iter").unwrap()));
    member.set("name", node::s("reduce"));
    call.set("fn", node::n(member));
    let a1 = Node::bare_new();
    a1.set("value", node::n(init.node("value").unwrap()));
    let lam = Node::new("lambda");
    lam.set("params", node::ss(vec![name.clone(), loop_n.str("var").unwrap_or_default()]));
    lam.set("body", node::n(n.node("value").unwrap()));
    let a2 = Node::bare_new();
    a2.set("value", node::n(lam));
    call.set("args", node::ls(vec![a1, a2]));
    let new = Node::new("let");
    new.set("name", node::s(name));
    new.set("value", node::n(call));
    Some((vec![init.clone(), loop_n.clone()], vec![new]))
}

fn fix_derive(n: &Node, anc: &[(Node, String)], module: &Node) -> Option<Vec<(Vec<Node>, Vec<Node>)>> {
    let call = anc.iter().rev().find(|(_, k)| k == "call").map(|(a, _)| a)?;
    let structs: HashMap<String, Node> = module.list("items").into_iter().filter(|it| it.k() == "struct").map(|it| (it.str("name").unwrap_or_default(), it)).collect();
    let struct_ = structs.get(&call.node("fn").unwrap().str("v").unwrap_or_default())?;
    let src_label = n.str("_from")?;
    let src_val = call.list("args").into_iter().find(|a| a.str("label").as_deref() == Some(&src_label))?.node("value")?;
    let field = struct_.list("members").into_iter().find(|m| m.k() == "field" && m.str("name").as_deref() == Some(&n.str("label").unwrap_or_default()))?;
    let derived = Node::new("let");
    derived.set("name", node::s(n.str("label").unwrap_or_default()));
    derived.set("value", node::n(replace_eq(&n.node("value").unwrap(), &src_val, &src_label)));
    let mut new_call = deep_clone(call);
    new_call.set(
        "args",
        node::ls(new_call.list("args").into_iter().filter(|a| a.str("label").as_deref() != n.str("label").as_deref()).collect()),
    );
    let holder = anc.iter().rev().find(|(_, k)| k == "let" || k == "do" || k == "guard").map(|(a, _)| a)?;
    let new_holder = swap_call(holder, call, &new_call);
    Some(vec![(vec![field], vec![derived]), (vec![holder.clone()], vec![new_holder])])
}

fn edit_for(spans: &HashMap<usize, (usize, usize, usize)>, old: &[Node], new_stmts: &[Node]) -> Value {
    let first = spans[&old[0].ptr()];
    let last = spans[&old.last().unwrap().ptr()];
    let depth = first.2;
    let mut sub = Printer::new();
    for s in new_stmts {
        sub.stmt(s, depth);
    }
    let text = sub.joined();
    json!({"line": first.0, "end_line": last.1, "text": text})
}

fn message(rule: &Rule, n: &Node) -> String {
    if rule.id.ends_with("no-nested-if") {
        "this if is inside another if's branch".into()
    } else if rule.id.ends_with("no-outer-mutation") {
        let name = n.str("name").unwrap_or_default();
        format!("`{name}` is re-bound inside an inner block; the outer `{name}` never changes")
    } else if rule.id.ends_with("derive-dont-store") {
        format!("field `{}` is computed from field `{}`: two sources of truth", n.str("label").unwrap_or_default(), n.str("_from").unwrap_or_default())
    } else if rule.id.ends_with("prefer-guard") {
        "one side of this if only fails; state it as a guard".into()
    } else if rule.id.ends_with("prose-names") {
        let name = n.str("name").filter(|s| !s.is_empty()).or_else(|| n.str("var").filter(|s| !s.is_empty()));
        format!("`{}` is too short to read as prose", name.unwrap_or_else(|| "None".into()))
    } else {
        rule.id.clone()
    }
}

pub fn check(src: &str, rules: &[Rule], file: &str) -> Result<Vec<Value>, parse::ParseError> {
    let module = parse(src)?;
    let mut pr = Printer::new();
    pr.module(&module);
    let f = facts(&module);
    let mut out = Vec::new();
    for r in rules {
        if r.severity == "allow" {
            continue;
        }
        let code = if r.severity == "must" { "JB3001" } else { "JB3002" };
        for h in run_query(&r.pattern, &module, &f) {
            let target = if pr.spans.contains_key(&h.node.ptr()) {
                h.node.clone()
            } else {
                h.anc.iter().rev().find(|(a, _)| pr.spans.contains_key(&a.ptr())).map(|(a, _)| a.clone()).unwrap_or_else(|| module.clone())
            };
            let (line, end_line, _) = pr.spans.get(&target.ptr()).copied().unwrap_or((1, 1, 0));
            let mut d = json!({
                "code": code,
                "rule": r.id,
                "severity": r.severity,
                "file": file,
                "line": line,
                "end_line": end_line,
                "message": message(r, &h.node),
                "because": r.because,
            });
            if let Some(fix) = &r.fix {
                let pairs = if fix == "flatten-nested-if" {
                    fix_flatten(&h.node, &h.anc).map(|p| vec![p])
                } else if fix == "loop-to-reduce" {
                    fix_reduce(&h.node, &h.anc).map(|p| vec![p])
                } else if fix == "store-to-derived" {
                    fix_derive(&h.node, &h.anc, &module)
                } else {
                    None
                };
                if let Some(pairs) = pairs {
                    let edits: Vec<Value> = pairs.iter().map(|(old, ns)| edit_for(&pr.spans, old, ns)).collect();
                    d["fix"] = json!({"title": fix, "edits": edits});
                }
            }
            out.push(d);
        }
    }
    Ok(out)
}

pub fn core_check(src: &str, file: &str) -> Result<Vec<Value>, parse::ParseError> {
    let module = parse(src)?;
    let mut pr = Printer::new();
    pr.module(&module);
    let f = facts(&module);
    let queries = [
        ("lambda >> call:effectful", "a lambda"),
        ("struct > let >> call:effectful", "a derived `let`"),
        ("module > let >> call:effectful", "a top-level `let`"),
        ("fn:gives-node >> call:effectful", "a function that gives `Node`"),
    ];
    let mut out = Vec::new();
    for (query, where_) in queries {
        for h in run_query(query, &module, &f) {
            let target = if pr.spans.contains_key(&h.node.ptr()) {
                h.node.clone()
            } else {
                h.anc.iter().rev().find(|(a, _)| pr.spans.contains_key(&a.ptr())).map(|(a, _)| a.clone()).unwrap_or_else(|| module.clone())
            };
            let (line, end_line, _) = pr.spans.get(&target.ptr()).copied().unwrap_or((1, 1, 0));
            let callee_fn = h.node.node("fn").unwrap();
            let callee = if callee_fn.k() == "name" {
                callee_fn.str("v").unwrap_or_default()
            } else {
                format!("{}.{}", callee_fn.node("obj").unwrap().str("v").unwrap_or_default(), callee_fn.str("name").unwrap_or_default())
            };
            out.push(json!({
                "code": "JB2011",
                "severity": "error",
                "file": file,
                "line": line,
                "end_line": end_line,
                "message": format!("`{callee}` performs an effect inside {where_}, which must be pure"),
                "because": "pure code can be cached, reordered and replayed (SPEC §10.6). do the calculation here and the effect in a statement, such as a `for each` body.",
            }));
        }
    }
    Ok(out)
}

pub struct Recheck {
    pub n: usize,
    pub mean: f64,
    pub stdev: f64,
    pub min: f64,
    pub max: f64,
    pub limit: f64,
    pub profile_ms: f64,
    pub purity_ms: f64,
    pub shadow_ms: f64,
}

/// 5 warmup runs, then 30. The budget stays 10 ms. This does not change it.
pub fn measure_recheck(src: &str, rules: &[Rule]) -> Result<Recheck, parse::ParseError> {
    let edited = src.replacen("\"below zero\"", "\"under zero\"", 1);
    if edited == src {
        panic!("the one-line edit did not apply");
    }
    let full = || -> Result<(), parse::ParseError> {
        check(&edited, rules, "counter")?;
        core_check(&edited, "counter")?;
        crate::shadow::check(&edited, "counter")?;
        Ok(())
    };
    for _ in 0..5 {
        full()?;
    }
    let mut samples = Vec::with_capacity(30);
    for _ in 0..30 {
        let t0 = std::time::Instant::now();
        full()?;
        samples.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    let n = samples.len();
    let mean = samples.iter().sum::<f64>() / n as f64;
    let var = samples.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1) as f64;
    let part = |mut body: Box<dyn FnMut() -> Result<(), parse::ParseError>>| -> Result<f64, parse::ParseError> {
        for _ in 0..5 {
            body()?;
        }
        let mut xs = Vec::with_capacity(20);
        for _ in 0..20 {
            let t0 = std::time::Instant::now();
            body()?;
            xs.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        Ok(xs.iter().sum::<f64>() / xs.len() as f64)
    };
    let profile_ms = part(Box::new(|| check(&edited, rules, "counter").map(|_| ())))?;
    let purity_ms = part(Box::new(|| core_check(&edited, "counter").map(|_| ())))?;
    let shadow_ms = part(Box::new(|| crate::shadow::check(&edited, "counter").map(|_| ())))?;
    Ok(Recheck {
        n,
        mean,
        stdev: var.sqrt(),
        min: samples.iter().copied().fold(f64::INFINITY, f64::min),
        max: samples.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        limit: 10.0,
        profile_ms,
        purity_ms,
        shadow_ms,
    })
}

