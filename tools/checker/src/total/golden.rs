//! Conformance cases for JCP-0004. Negative programs are real `.jb` files.
//! Value rows are golden expressions plus the collection and short-circuit rules.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::eval::{self, Assoc, Bag};
use super::types;

pub struct Report {
    pub section: &'static str,
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

pub fn suite(root: &Path) -> Result<Vec<Report>, String> {
    let mut out = Vec::new();
    let neg = root.join("conformance/ops/negative");
    let mut files = fs::read_dir(&neg)
        .map_err(|e| format!("{}: {e}", neg.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("jb"))
        .collect::<Vec<_>>();
    files.sort();
    for path in files {
        out.push(check_negative(root, &path)?);
    }
    let val = root.join("conformance/ops/value");
    let mut files = fs::read_dir(&val)
        .map_err(|e| format!("{}: {e}", val.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("jb"))
        .collect::<Vec<_>>();
    files.sort();
    for path in files {
        out.push(check_value(root, &path)?);
    }
    let golden =
        fs::read_to_string(root.join("conformance/ops/golden.json")).map_err(|e| e.to_string())?;
    let json: Value = serde_json::from_str(&golden).map_err(|e| e.to_string())?;
    out.extend(snippets(
        json.get("snippets")
            .and_then(|v| v.as_array())
            .ok_or("snippets")?,
    ));
    out.extend(enums(
        json.get("enums")
            .and_then(|v| v.as_array())
            .ok_or("enums")?,
    ));
    out.extend(maps(
        json.get("maps").and_then(|v| v.as_array()).ok_or("maps")?,
    ));
    out.extend(sets(
        json.get("sets").and_then(|v| v.as_array()).ok_or("sets")?,
    ));
    out.extend(extras());
    Ok(out)
}

fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn directive(src: &str, key: &str) -> Option<String> {
    for line in src.lines() {
        let rest = line.strip_prefix("-- ")?;
        if let Some(v) = rest.strip_prefix(key) {
            return Some(v.trim().to_string());
        }
    }
    None
}

fn codes(errors: &[Value]) -> Vec<String> {
    let mut codes: Vec<String> = errors
        .iter()
        .filter_map(|d| d["code"].as_str().map(str::to_string))
        .collect();
    codes.sort();
    codes.dedup();
    codes
}

fn section_for(code: &str) -> &'static str {
    match code {
        "JB2016" => "9.3",
        "JB2017" => "14.3",
        "JB2018" | "JB2007" | "JB2019" | "JB2020" => "9.4",
        "JB2003" => "9.6",
        _ => "8.1",
    }
}

fn check_negative(root: &Path, path: &Path) -> Result<Report, String> {
    let src = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let name = path.file_name().unwrap().to_string_lossy().to_string();
    let want = directive(&src, "expect:").ok_or_else(|| format!("{name} has no expect"))?;
    let file = rel(root, path);
    let analysis = types::analyze(&src, &file).map_err(|e| format!("{name}: {}", e.msg))?;
    let got = codes(&analysis.errors);
    let (ok, detail) = if want == "clean" {
        let type_ok = match directive(&src, "type:") {
            Some(t) => analysis.body.as_deref() == Some(t.as_str()),
            None => true,
        };
        let ok = got.is_empty() && type_ok;
        let detail = if ok {
            String::new()
        } else {
            format!("codes={got:?} body={:?}", analysis.body)
        };
        (ok, detail)
    } else {
        let ok = got == vec![want.clone()];
        let detail = if ok {
            String::new()
        } else {
            format!("got {got:?}")
        };
        (ok, detail)
    };
    Ok(Report {
        section: section_for(&want),
        name: format!("ops {name} -> {want}"),
        ok,
        detail,
    })
}

fn check_value(root: &Path, path: &Path) -> Result<Report, String> {
    let src = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let name = path.file_name().unwrap().to_string_lossy().to_string();
    let file = rel(root, path);
    let analysis = types::analyze(&src, &file).map_err(|e| format!("{name}: {}", e.msg))?;
    let got = codes(&analysis.errors);
    if !got.is_empty() {
        return Ok(Report {
            section: "8.1",
            name: format!("value {name} typechecks"),
            ok: false,
            detail: format!("{got:?}"),
        });
    }
    let ran = eval::eval_program(&src).map_err(|e| format!("{name}: {e}"))?;
    let (ok, detail) = if let Some(code) = directive(&src, "panic:") {
        match ran {
            Err(c) => (
                c == code,
                if c == code {
                    String::new()
                } else {
                    format!("got panic {c}")
                },
            ),
            Ok(v) => (false, format!("got value {}", eval::show(&v))),
        }
    } else if let Some(want) = directive(&src, "value:") {
        match ran {
            Ok(v) => {
                let got = eval::show(&v);
                (
                    got == want,
                    if got == want {
                        String::new()
                    } else {
                        format!("got {got}")
                    },
                )
            }
            Err(c) => (false, format!("panicked {c}")),
        }
    } else {
        (false, "missing value or panic directive".into())
    };
    Ok(Report {
        section: "8.1",
        name: format!("value {name}"),
        ok,
        detail,
    })
}

fn snippets(rows: &[Value]) -> Vec<Report> {
    rows.iter()
        .map(|row| {
            let id = row["id"].as_str().unwrap_or("snippet");
            let expr = row["expr"].as_str().unwrap_or("");
            let ran = eval::eval_snippet(expr);
            let (ok, detail) = match (ran, row.get("panic"), row.get("value")) {
                (Ok(Err(code)), Some(want), _) => {
                    let want = want.as_str().unwrap_or("");
                    (
                        code == want,
                        if code == want {
                            String::new()
                        } else {
                            format!("got panic {code}")
                        },
                    )
                }
                (Ok(Ok(v)), None, Some(want)) => {
                    let got = eval::show(&v);
                    let want = want.as_str().unwrap_or("");
                    (
                        got == want,
                        if got == want {
                            String::new()
                        } else {
                            format!("got {got}")
                        },
                    )
                }
                (Ok(other), _, _) => (false, format!("unexpected {other:?}")),
                (Err(e), _, _) => (false, e),
            };
            let section = if id.starts_with("float-nan-is") || id.starts_with("float-negzero-is") {
                "9.6"
            } else {
                "8.1"
            };
            Report {
                section,
                name: format!("golden {id}"),
                ok,
                detail,
            }
        })
        .collect()
}

fn enums(rows: &[Value]) -> Vec<Report> {
    rows.iter()
        .map(|row| {
            let id = row["id"].as_str().unwrap_or("enum");
            let cases: Vec<String> = row["cases"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_string())
                .collect();
            let op = row["op"].as_str().unwrap();
            let left = row["left"].as_str().unwrap();
            let right = row["right"].as_str().unwrap();
            let want = row["value"].as_str().unwrap() == "true";
            match eval::enum_cmp(&cases, op, left, right) {
                Ok(got) => Report {
                    section: "8.4",
                    name: format!("golden {id}"),
                    ok: got == want,
                    detail: if got == want {
                        String::new()
                    } else {
                        format!("got {got}")
                    },
                },
                Err(e) => Report {
                    section: "8.4",
                    name: format!("golden {id}"),
                    ok: false,
                    detail: e,
                },
            }
        })
        .collect()
}

fn maps(rows: &[Value]) -> Vec<Report> {
    rows.iter()
        .map(|row| {
            let id = row["id"].as_str().unwrap_or("map");
            if let Some(ops) = row.get("ops") {
                let mut map = Assoc::new();
                for op in ops.as_array().unwrap() {
                    let kind = op[0].as_str().unwrap();
                    let key = op[1].as_str().unwrap();
                    if kind == "set" {
                        map.set(key, op[2].as_str().unwrap());
                    } else {
                        map.remove(key);
                    }
                }
                let keys: Vec<&str> = row["keys"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap())
                    .collect();
                let mut ok = map.keys() == keys;
                let mut detail = if ok {
                    String::new()
                } else {
                    format!("keys {:?}", map.keys())
                };
                if let Some(pair) = row.get("get") {
                    let got = map.get(pair[0].as_str().unwrap());
                    let want = pair[1].as_str().unwrap();
                    if got != Some(want) {
                        ok = false;
                        detail = format!("get {got:?}");
                    }
                }
                Report {
                    section: "14.3",
                    name: format!("golden {id}"),
                    ok,
                    detail,
                }
            } else {
                let left = assoc(row.get("left").unwrap());
                let right = assoc(row.get("right").unwrap());
                let want = row["eq"].as_bool().unwrap();
                let got = left.eq_entries(&right);
                let order_differs = row
                    .get("order_differs")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let order_ok = !order_differs || left.keys() != right.keys();
                Report {
                    section: "9.6",
                    name: format!("golden {id}"),
                    ok: got == want && order_ok,
                    detail: if got == want && order_ok {
                        String::new()
                    } else {
                        format!("eq {got} keys {:?} vs {:?}", left.keys(), right.keys())
                    },
                }
            }
        })
        .collect()
}

fn assoc(v: &Value) -> Assoc {
    let mut map = Assoc::new();
    for pair in v.as_array().unwrap() {
        map.set(pair[0].as_str().unwrap(), pair[1].as_str().unwrap());
    }
    map
}

fn sets(rows: &[Value]) -> Vec<Report> {
    rows.iter()
        .map(|row| {
            let id = row["id"].as_str().unwrap_or("set");
            if let Some(ops) = row.get("ops") {
                let mut bag = Bag::new();
                for op in ops.as_array().unwrap() {
                    let kind = op[0].as_str().unwrap();
                    let item = op[1].as_str().unwrap();
                    if kind == "add" {
                        bag.add(item);
                    } else {
                        bag.remove(item);
                    }
                }
                let items: Vec<&str> = row["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_str().unwrap())
                    .collect();
                let ok = bag.items() == items;
                Report {
                    section: "14.3",
                    name: format!("golden {id}"),
                    ok,
                    detail: if ok {
                        String::new()
                    } else {
                        format!("{:?}", bag.items())
                    },
                }
            } else {
                let left = bag_of(row.get("left").unwrap());
                let right = bag_of(row.get("right").unwrap());
                let want = row["eq"].as_bool().unwrap();
                let got = left.eq_items(&right);
                Report {
                    section: "9.6",
                    name: format!("golden {id}"),
                    ok: got == want,
                    detail: if got == want {
                        String::new()
                    } else {
                        format!("eq {got}")
                    },
                }
            }
        })
        .collect()
}

fn bag_of(v: &Value) -> Bag {
    let mut bag = Bag::new();
    for item in v.as_array().unwrap() {
        bag.add(item.as_str().unwrap());
    }
    bag
}

fn extras() -> Vec<Report> {
    let mut out = Vec::new();
    let (v, ran) = eval::bool_and(false, || true);
    out.push(flag("9.3", "and skips on false", v == false && !ran));
    let (v, ran) = eval::bool_and(true, || true);
    out.push(flag("9.3", "and evaluates on true", v && ran));
    let (v, ran) = eval::bool_or(true, || false);
    out.push(flag("9.3", "or skips on true", v && !ran));
    let (v, ran) = eval::bool_or(false, || true);
    out.push(flag("9.3", "or evaluates on false", v && ran));
    let (v, ran) = eval::or_else_int(Some(3), || 0);
    out.push(flag("9.4", "or else skips on success", v == 3 && !ran));
    let (v, ran) = eval::or_else_int(None, || 0);
    out.push(flag(
        "9.4",
        "or else takes the right on nothing",
        v == 0 && ran,
    ));
    let overflow = eval::fadd(f64::MAX, f64::MAX);
    out.push(flag(
        "8.1",
        "float overflow is infinity",
        overflow.is_infinite(),
    ));
    let neg0 = eval::fneg(0.0);
    out.push(flag(
        "8.1",
        "float negation of 0.0 is -0.0",
        neg0 == 0.0 && neg0.is_sign_negative(),
    ));
    let pos0 = eval::fneg(neg0);
    out.push(flag(
        "8.1",
        "float negation of -0.0 is 0.0",
        pos0 == 0.0 && !pos0.is_sign_negative(),
    ));
    out.push(flag(
        "8.1",
        "negating Int.min panics JB5001",
        eval::int_neg(i64::MIN) == Err("JB5001"),
    ));
    let (checked, bad) = eval::identity_grid();
    out.push(Report {
        section: "8.1",
        name: format!("integer division identity checked {checked}"),
        ok: bad == 0 && checked > 0,
        detail: if bad == 0 {
            String::new()
        } else {
            format!("{bad} mismatches")
        },
    });
    out
}

fn flag(section: &'static str, name: &str, ok: bool) -> Report {
    Report {
        section,
        name: format!("golden {name}"),
        ok,
        detail: String::new(),
    }
}
