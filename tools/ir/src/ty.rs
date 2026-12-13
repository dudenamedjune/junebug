//! Types that appear in the typed IR.
//!
//! `Var` exists only while the checker is still solving a type.
//! A verified module has none.
//! `Param` is a source type parameter (`T`, `A`, `K`, `V`), not a machine type.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ty {
    Int,
    Float,
    Bool,
    Text,
    Nothing,
    Never,
    List(Box<Ty>),
    Map(Box<Ty>, Box<Ty>),
    Set(Box<Ty>),
    /// `fail == None` is `T or nothing`. `fail == Some(E)` is `T or E`.
    Or {
        ok: Box<Ty>,
        fail: Option<Box<Ty>>,
    },
    Named {
        name: String,
        args: Vec<Ty>,
    },
    Func {
        params: Vec<Ty>,
        ret: Box<Ty>,
    },
    Param(String),
    Var(u32),
}

impl Ty {
    pub fn named(name: impl Into<String>, args: Vec<Ty>) -> Self {
        Ty::Named {
            name: name.into(),
            args,
        }
    }

    pub fn list(inner: Ty) -> Self {
        Ty::List(Box::new(inner))
    }

    pub fn map(key: Ty, value: Ty) -> Self {
        Ty::Map(Box::new(key), Box::new(value))
    }

    pub fn set(inner: Ty) -> Self {
        Ty::Set(Box::new(inner))
    }

    pub fn maybe(ok: Ty) -> Self {
        Ty::Or {
            ok: Box::new(ok),
            fail: None,
        }
    }

    pub fn result(ok: Ty, err: Ty) -> Self {
        Ty::Or {
            ok: Box::new(ok),
            fail: Some(Box::new(err)),
        }
    }

    pub fn func(params: Vec<Ty>, ret: Ty) -> Self {
        Ty::Func {
            params,
            ret: Box::new(ret),
        }
    }

    pub fn param(name: impl Into<String>) -> Self {
        Ty::Param(name.into())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeDef {
    pub name: String,
    pub params: Vec<String>,
    pub body: TypeBody,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypeBody {
    Record { fields: Vec<(String, Ty)> },
    Enum { cases: Vec<EnumCase> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnumCase {
    pub name: String,
    pub fields: Vec<(String, Ty)>,
}

pub fn fmt_ty(ty: &Ty) -> String {
    match ty {
        Ty::Int => "Int".into(),
        Ty::Float => "Float".into(),
        Ty::Bool => "Bool".into(),
        Ty::Text => "Text".into(),
        Ty::Nothing => "Nothing".into(),
        Ty::Never => "Never".into(),
        Ty::List(t) => format!("List of {}", fmt_arg(t)),
        Ty::Map(k, v) => format!("Map of {} and {}", fmt_arg(k), fmt_arg(v)),
        Ty::Set(t) => format!("Set of {}", fmt_arg(t)),
        Ty::Or { ok, fail: None } => format!("{} or nothing", fmt_arg(ok)),
        Ty::Or { ok, fail: Some(e) } => format!("{} or {}", fmt_arg(ok), fmt_arg(e)),
        Ty::Named { name, args } if args.is_empty() => name.clone(),
        Ty::Named { name, args } => {
            let parts = args.iter().map(fmt_arg).collect::<Vec<_>>().join(" and ");
            format!("{name} of {parts}")
        }
        Ty::Func { params, ret } => {
            let ps = params.iter().map(fmt_ty).collect::<Vec<_>>().join(", ");
            format!("({ps}) gives {}", fmt_ty(ret))
        }
        Ty::Param(name) => name.clone(),
        Ty::Var(id) => format!("?{id}"),
    }
}

fn fmt_arg(ty: &Ty) -> String {
    let complex = match ty {
        Ty::List(_) | Ty::Map(_, _) | Ty::Set(_) | Ty::Or { .. } | Ty::Func { .. } => true,
        Ty::Named { args, .. } => !args.is_empty(),
        _ => false,
    };
    if complex {
        format!("({})", fmt_ty(ty))
    } else {
        fmt_ty(ty)
    }
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&fmt_ty(self))
    }
}

fn rec(name: &str, params: &[&str], fields: &[(&str, Ty)]) -> TypeDef {
    TypeDef {
        name: name.into(),
        params: params.iter().map(|s| (*s).to_string()).collect(),
        body: TypeBody::Record {
            fields: fields
                .iter()
                .map(|(n, t)| ((*n).to_string(), t.clone()))
                .collect(),
        },
    }
}

fn en(name: &str, params: &[&str], cases: &[(&str, &[(&str, Ty)])]) -> TypeDef {
    TypeDef {
        name: name.into(),
        params: params.iter().map(|s| (*s).to_string()).collect(),
        body: TypeBody::Enum {
            cases: cases
                .iter()
                .map(|(n, fields)| EnumCase {
                    name: (*n).to_string(),
                    fields: fields
                        .iter()
                        .map(|(fnm, t)| ((*fnm).to_string(), t.clone()))
                        .collect(),
                })
                .collect(),
        },
    }
}

/// Adapter schema from SPEC §14.6, in declaration order.
/// `Entry` is not here: it is emitted only when a program uses map entries.
pub fn adapter_schema() -> Vec<TypeDef> {
    let a = Ty::param("A");
    let node = Ty::named("Node", vec![a.clone()]);
    let role = Ty::named("Role", vec![]);
    let axis = Ty::named("Axis", vec![]);
    let row = Ty::named("Row", vec![a.clone()]);
    vec![
        en(
            "Role",
            &[],
            &[
                ("title", &[]),
                ("body", &[]),
                ("label", &[]),
                ("error", &[]),
                ("smallPrint", &[]),
                ("code", &[]),
            ],
        ),
        en("Axis", &[], &[("down", &[]), ("beside", &[])]),
        rec(
            "Row",
            &["A"],
            &[
                ("key", Ty::Text),
                ("title", Ty::Text),
                ("subtitle", Ty::Text),
                ("action", a.clone()),
            ],
        ),
        en(
            "Node",
            &["A"],
            &[
                ("text", &[("value", Ty::Text), ("role", role)]),
                (
                    "stack",
                    &[("axis", axis), ("children", Ty::list(node.clone()))],
                ),
                ("list", &[("rows", Ty::list(row))]),
                (
                    "button",
                    &[
                        ("label", Ty::Text),
                        ("enabled", Ty::Bool),
                        ("action", a.clone()),
                    ],
                ),
                (
                    "field",
                    &[("field", Ty::Text), ("value", Ty::Text), ("hint", Ty::Text)],
                ),
                (
                    "picture",
                    &[("source", Ty::Text), ("description", Ty::Text)],
                ),
                ("gap", &[("size", Ty::Int)]),
                ("scrolling", &[("child", node)]),
                ("waiting", &[("text", Ty::Text)]),
                (
                    "switch",
                    &[
                        ("field", Ty::Text),
                        ("value", Ty::Bool),
                        ("label", Ty::Text),
                    ],
                ),
                ("link", &[("label", Ty::Text), ("action", a)]),
                ("rule", &[]),
            ],
        ),
    ]
}

pub fn indexed_schema() -> TypeDef {
    rec("Indexed", &["T"], &[("index", Ty::Int), ("value", Ty::param("T"))])
}

pub fn entry_schema() -> TypeDef {
    rec(
        "Entry",
        &["K", "V"],
        &[("key", Ty::param("K")), ("value", Ty::param("V"))],
    )
}

pub fn fmt_typedef(def: &TypeDef) -> String {
    let mut out = String::new();
    out.push_str("type ");
    out.push_str(&def.name);
    if !def.params.is_empty() {
        out.push_str(" of ");
        out.push_str(&def.params.join(" and "));
    }
    out.push('\n');
    match &def.body {
        TypeBody::Record { fields } => {
            for (name, ty) in fields {
                out.push_str(&format!("  {name}: {}\n", fmt_ty(ty)));
            }
        }
        TypeBody::Enum { cases } => {
            for case in cases {
                if case.fields.is_empty() {
                    out.push_str(&format!("  {}\n", case.name));
                } else {
                    let fs = case
                        .fields
                        .iter()
                        .map(|(n, t)| format!("{n}: {}", fmt_ty(t)))
                        .collect::<Vec<_>>()
                        .join(", ");
                    out.push_str(&format!("  {}({fs})\n", case.name));
                }
            }
        }
    }
    out
}

/// True when `ty` contains a `Float`, including through nominals in `lookup`.
pub fn contains_float(ty: &Ty, lookup: &dyn Fn(&str) -> Option<TypeDef>) -> bool {
    contains(ty, lookup, true, &mut Vec::new())
}

pub fn contains_fun(ty: &Ty, lookup: &dyn Fn(&str) -> Option<TypeDef>) -> bool {
    contains(ty, lookup, false, &mut Vec::new())
}

fn contains(
    ty: &Ty,
    lookup: &dyn Fn(&str) -> Option<TypeDef>,
    float: bool,
    stack: &mut Vec<String>,
) -> bool {
    match ty {
        Ty::Float => float,
        Ty::Func { .. } => !float,
        Ty::List(t) | Ty::Set(t) => contains(t, lookup, float, stack),
        Ty::Map(k, v) => contains(k, lookup, float, stack) || contains(v, lookup, float, stack),
        Ty::Or { ok, fail } => {
            contains(ok, lookup, float, stack)
                || fail
                    .as_ref()
                    .is_some_and(|e| contains(e, lookup, float, stack))
        }
        Ty::Named { name, args } => {
            if stack.iter().any(|s| s == name) {
                return false;
            }
            if args.iter().any(|a| contains(a, lookup, float, stack)) {
                return true;
            }
            let Some(def) = lookup(name) else {
                return false;
            };
            stack.push(name.clone());
            let hit = match &def.body {
                TypeBody::Record { fields } => fields
                    .iter()
                    .any(|(_, t)| contains_subst(t, &def.params, args, lookup, float, stack)),
                TypeBody::Enum { cases } => cases
                    .iter()
                    .flat_map(|c| c.fields.iter())
                    .any(|(_, t)| contains_subst(t, &def.params, args, lookup, float, stack)),
            };
            stack.pop();
            hit
        }
        _ => false,
    }
}

fn contains_subst(
    ty: &Ty,
    params: &[String],
    args: &[Ty],
    lookup: &dyn Fn(&str) -> Option<TypeDef>,
    float: bool,
    stack: &mut Vec<String>,
) -> bool {
    match ty {
        Ty::Param(name) => params
            .iter()
            .position(|p| p == name)
            .and_then(|i| args.get(i))
            .is_some_and(|a| contains(a, lookup, float, stack)),
        other => contains(other, lookup, float, stack),
    }
}

pub fn subst_params(ty: &Ty, params: &[String], args: &[Ty]) -> Ty {
    match ty {
        Ty::Param(name) => params
            .iter()
            .position(|p| p == name)
            .and_then(|i| args.get(i).cloned())
            .unwrap_or_else(|| Ty::Param(name.clone())),
        Ty::List(t) => Ty::list(subst_params(t, params, args)),
        Ty::Set(t) => Ty::set(subst_params(t, params, args)),
        Ty::Map(k, v) => Ty::map(subst_params(k, params, args), subst_params(v, params, args)),
        Ty::Or { ok, fail } => Ty::Or {
            ok: Box::new(subst_params(ok, params, args)),
            fail: fail
                .as_ref()
                .map(|e| Box::new(subst_params(e, params, args))),
        },
        Ty::Named { name, args: inner } => Ty::named(
            name,
            inner
                .iter()
                .map(|t| subst_params(t, params, args))
                .collect(),
        ),
        Ty::Func { params: ps, ret } => Ty::func(
            ps.iter().map(|t| subst_params(t, params, args)).collect(),
            subst_params(ret, params, args),
        ),
        other => other.clone(),
    }
}
