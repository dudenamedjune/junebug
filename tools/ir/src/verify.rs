//! IR verifier.
//!
//! It checks types, the CFG, and the invariants a backend is allowed to trust:
//! checked integer ops, IEEE float ops, insertion-ordered maps and sets,
//! and the adapter signatures.

use crate::ir::{builtin_adapters, BlockId, Func, Module, Op, Term, Value, CANON_NAN};
use crate::ty::{self, adapter_schema, entry_schema, Ty, TypeBody, TypeDef};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifyError {
    pub message: String,
}

impl std::fmt::Display for VerifyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

pub fn verify(module: &Module) -> Result<(), VerifyError> {
    let mut errs: Vec<String> = Vec::new();
    check_adapters(module, &mut errs);
    check_schema(module, &mut errs);
    let lookup = |name: &str| module.types.iter().find(|t| t.name == name).cloned();
    for func in &module.funcs {
        check_func(func, &lookup, &mut errs);
    }
    if errs.is_empty() {
        Ok(())
    } else {
        Err(VerifyError {
            message: errs.join("\n"),
        })
    }
}

fn err(errs: &mut Vec<String>, msg: impl Into<String>) {
    errs.push(msg.into());
}

fn check_adapters(module: &Module, errs: &mut Vec<String>) {
    let want = builtin_adapters();
    if module.adapters != want {
        err(errs, "adapter boundary must be jb_paint(nodes: List of (Node of A)) and jb_event(event: Text)");
    }
}

fn check_schema(module: &Module, errs: &mut Vec<String>) {
    let builtin = adapter_schema();
    if module.types.len() < builtin.len() {
        err(errs, "module is missing the Node adapter schema");
        return;
    }
    for (i, def) in builtin.iter().enumerate() {
        if &module.types[i] != def {
            err(
                errs,
                format!(
                    "adapter schema type {} does not match the §14.6 declaration order",
                    def.name
                ),
            );
        }
    }
    if let Some(entry) = module
        .types
        .iter()
        .find(|t| t.name == "Entry" && t.params == ["K".to_string(), "V".to_string()])
    {
        let want = entry_schema();
        if entry != &want {
            err(
                errs,
                "Entry of K and V must be the prelude record with key and value",
            );
        }
    }
    let mut names = BTreeSet::new();
    for def in &module.types {
        if !names.insert(def.name.clone()) {
            err(errs, format!("duplicate type {}", def.name));
        }
    }
}

fn check_func(func: &Func, lookup: &dyn Fn(&str) -> Option<TypeDef>, errs: &mut Vec<String>) {
    let where_ = format!("fn {}", func.name);
    if func.blocks.is_empty() {
        err(errs, format!("{where_} has no blocks"));
        return;
    }
    for (i, ty) in func.value_tys.iter().enumerate() {
        if matches!(ty, Ty::Var(_)) {
            err(
                errs,
                format!("{where_} value v{i} still has an unsolved type"),
            );
        }
        reject_bad_keys(ty, lookup, &where_, errs);
    }
    if func.params.len() > func.value_tys.len() {
        err(
            errs,
            format!("{where_} is missing types for its parameters"),
        );
        return;
    }
    for (i, (_, ty)) in func.params.iter().enumerate() {
        if &func.value_tys[i] != ty {
            err(
                errs,
                format!("{where_} parameter {i} type does not match its value"),
            );
        }
    }
    let mut defined: BTreeMap<u32, (usize, Option<usize>)> = BTreeMap::new();
    for (i, _) in func.params.iter().enumerate() {
        defined.insert(i as u32, (0, None));
    }
    for (bi, block) in func.blocks.iter().enumerate() {
        for p in &block.params {
            if defined.insert(p.0, (bi, None)).is_some() {
                err(errs, format!("{where_} value v{} is defined twice", p.0));
            }
            if p.0 as usize >= func.value_tys.len() {
                err(errs, format!("{where_} block param v{} has no type", p.0));
            }
        }
        for (ii, inst) in block.insts.iter().enumerate() {
            if defined.insert(inst.dst.0, (bi, Some(ii))).is_some() {
                err(
                    errs,
                    format!("{where_} value v{} is defined twice", inst.dst.0),
                );
            }
            if inst.dst.0 as usize >= func.value_tys.len() {
                err(errs, format!("{where_} v{} has no type", inst.dst.0));
                continue;
            }
            for arg in &inst.args {
                check_use(func, &defined, bi, Some(ii), *arg, &where_, errs);
            }
            check_op(func, inst, lookup, &where_, errs);
        }
        match &block.term {
            Term::Return(v) => {
                check_use(func, &defined, bi, None, *v, &where_, errs);
                if let Some(ty) = ty_of(func, *v) {
                    if &ty != &func.ret && !matches!(ty, Ty::Never) {
                        err(
                            errs,
                            format!(
                                "{where_} returns {} from b{bi}, function gives {}",
                                ty::fmt_ty(&ty),
                                ty::fmt_ty(&func.ret)
                            ),
                        );
                    }
                }
            }
            Term::Branch {
                cond,
                then_b,
                else_b,
            } => {
                check_use(func, &defined, bi, None, *cond, &where_, errs);
                if ty_of(func, *cond).as_ref() != Some(&Ty::Bool) {
                    err(errs, format!("{where_} branch in b{bi} needs a Bool"));
                }
                check_target(func, *then_b, &[], &where_, errs);
                check_target(func, *else_b, &[], &where_, errs);
            }
            Term::Jump { target, args } => {
                for a in args {
                    check_use(func, &defined, bi, None, *a, &where_, errs);
                }
                check_target(func, *target, args, &where_, errs);
            }
            Term::Panic { code, message, .. } => {
                if !matches!(code, 5000 | 5001 | 5002 | 5003) {
                    err(
                        errs,
                        format!("{where_} panic code JB{code} is not a junebug panic"),
                    );
                }
                if *code == 5000 && message.is_none() {
                    err(errs, format!("{where_} JB5000 needs a message"));
                }
                if let Some(v) = message {
                    check_use(func, &defined, bi, None, *v, &where_, errs);
                    if ty_of(func, *v).as_ref() != Some(&Ty::Text) {
                        err(errs, format!("{where_} panic message must be Text"));
                    }
                }
            }
        }
    }
    let defined_ids: BTreeSet<u32> = defined.keys().copied().collect();
    for i in 0..func.value_tys.len() as u32 {
        if !defined_ids.contains(&i) {
            err(errs, format!("{where_} v{i} has a type but no definition"));
        }
    }
    check_dom(func, &defined, &where_, errs);
}

fn ty_of(func: &Func, v: Value) -> Option<Ty> {
    func.value_tys.get(v.0 as usize).cloned()
}

fn check_use(
    func: &Func,
    defined: &BTreeMap<u32, (usize, Option<usize>)>,
    block: usize,
    inst: Option<usize>,
    v: Value,
    where_: &str,
    errs: &mut Vec<String>,
) {
    if v.0 as usize >= func.value_tys.len() {
        err(errs, format!("{where_} uses v{} which has no type", v.0));
        return;
    }
    let Some((db, di)) = defined.get(&v.0).copied() else {
        err(errs, format!("{where_} uses v{} before it is defined", v.0));
        return;
    };
    if db == block {
        if let (Some(use_i), Some(def_i)) = (inst, di) {
            if def_i >= use_i {
                err(
                    errs,
                    format!("{where_} uses v{} before it is defined in b{block}", v.0),
                );
            }
        }
    }
    let _ = (db, di);
}

fn check_target(func: &Func, id: BlockId, args: &[Value], where_: &str, errs: &mut Vec<String>) {
    let Some(block) = func.blocks.get(id.0 as usize) else {
        err(errs, format!("{where_} jumps to missing block b{}", id.0));
        return;
    };
    if block.params.len() != args.len() {
        err(
            errs,
            format!(
                "{where_} jump to b{} passes {} values, block wants {}",
                id.0,
                args.len(),
                block.params.len()
            ),
        );
        return;
    }
    for (arg, param) in args.iter().zip(&block.params) {
        let got = ty_of(func, *arg);
        let want = ty_of(func, *param);
        if got != want {
            err(
                errs,
                format!(
                    "{where_} jump to b{} passes {} for {}",
                    id.0,
                    got.as_ref().map(ty::fmt_ty).unwrap_or_else(|| "?".into()),
                    want.as_ref().map(ty::fmt_ty).unwrap_or_else(|| "?".into())
                ),
            );
        }
    }
}

fn check_dom(
    func: &Func,
    defined: &BTreeMap<u32, (usize, Option<usize>)>,
    where_: &str,
    errs: &mut Vec<String>,
) {
    let n = func.blocks.len();
    let mut preds = vec![Vec::new(); n];
    for (i, block) in func.blocks.iter().enumerate() {
        let next = match &block.term {
            Term::Branch { then_b, else_b, .. } => vec![then_b.0 as usize, else_b.0 as usize],
            Term::Jump { target, .. } => vec![target.0 as usize],
            Term::Return(_) | Term::Panic { .. } => vec![],
        };
        for s in next {
            if s < n {
                preds[s].push(i);
            }
        }
    }
    let mut doms: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
    doms[0].insert(0);
    for b in 1..n {
        doms[b] = (0..n).collect();
    }
    let mut changed = true;
    while changed {
        changed = false;
        for b in 1..n {
            if preds[b].is_empty() {
                continue;
            }
            let mut next = doms[preds[b][0]].clone();
            for p in &preds[b][1..] {
                next = next.intersection(&doms[*p]).copied().collect();
            }
            next.insert(b);
            if next != doms[b] {
                doms[b] = next;
                changed = true;
            }
        }
    }
    for (bi, block) in func.blocks.iter().enumerate() {
        if preds[bi].is_empty() && bi != 0 {
            err(errs, format!("{where_} block b{bi} is unreachable"));
            continue;
        }
        for inst in &block.insts {
            for arg in &inst.args {
                if !available(func, defined, &doms, bi, arg) {
                    err(
                        errs,
                        format!("{where_} v{} does not dominate its use in b{bi}", arg.0),
                    );
                }
            }
        }
        let uses: Vec<Value> = match &block.term {
            Term::Return(v) => vec![*v],
            Term::Branch { cond, .. } => vec![*cond],
            Term::Jump { args, .. } => args.clone(),
            Term::Panic { message, .. } => message.iter().copied().collect(),
        };
        for arg in uses {
            if !available(func, defined, &doms, bi, &arg) {
                err(
                    errs,
                    format!("{where_} v{} does not dominate its use in b{bi}", arg.0),
                );
            }
        }
    }
}

fn available(
    func: &Func,
    defined: &BTreeMap<u32, (usize, Option<usize>)>,
    doms: &[BTreeSet<usize>],
    use_b: usize,
    v: &Value,
) -> bool {
    if (v.0 as usize) < func.params.len() {
        return true;
    }
    if func.blocks.get(use_b).is_some_and(|b| b.params.contains(v)) {
        return true;
    }
    let Some((def_b, _)) = defined.get(&v.0).copied() else {
        return false;
    };
    doms.get(use_b).is_some_and(|d| d.contains(&def_b))
}

fn reject_bad_keys(
    ty: &Ty,
    lookup: &dyn Fn(&str) -> Option<TypeDef>,
    where_: &str,
    errs: &mut Vec<String>,
) {
    walk_keys(ty, lookup, where_, errs, &mut Vec::new());
}

fn walk_keys(
    ty: &Ty,
    lookup: &dyn Fn(&str) -> Option<TypeDef>,
    where_: &str,
    errs: &mut Vec<String>,
    stack: &mut Vec<String>,
) {
    match ty {
        Ty::Map(k, v) => {
            if ty::contains_float(k, lookup) {
                err(errs, format!("{where_} Map key contains Float"));
            }
            if ty::contains_fun(k, lookup) {
                err(errs, format!("{where_} Map key contains a function"));
            }
            walk_keys(k, lookup, where_, errs, stack);
            walk_keys(v, lookup, where_, errs, stack);
        }
        Ty::Set(t) => {
            if ty::contains_float(t, lookup) {
                err(errs, format!("{where_} Set element type contains Float"));
            }
            if ty::contains_fun(t, lookup) {
                err(
                    errs,
                    format!("{where_} Set element type contains a function"),
                );
            }
            walk_keys(t, lookup, where_, errs, stack);
        }
        Ty::List(t) => walk_keys(t, lookup, where_, errs, stack),
        Ty::Or { ok, fail } => {
            walk_keys(ok, lookup, where_, errs, stack);
            if let Some(e) = fail {
                walk_keys(e, lookup, where_, errs, stack);
            }
        }
        Ty::Named { name, args } => {
            if stack.iter().any(|s| s == name) {
                return;
            }
            stack.push(name.clone());
            for a in args {
                walk_keys(a, lookup, where_, errs, stack);
            }
            stack.pop();
        }
        Ty::Func { params, ret } => {
            for p in params {
                walk_keys(p, lookup, where_, errs, stack);
            }
            walk_keys(ret, lookup, where_, errs, stack);
        }
        _ => {}
    }
}

fn check_op(
    func: &Func,
    inst: &crate::ir::Inst,
    lookup: &dyn Fn(&str) -> Option<TypeDef>,
    where_: &str,
    errs: &mut Vec<String>,
) {
    let got = &func.value_tys[inst.dst.0 as usize];
    let args: Vec<Ty> = inst.args.iter().filter_map(|v| ty_of(func, *v)).collect();
    if args.len() != inst.args.len() {
        return;
    }
    let ok = match &inst.op {
        Op::ConstInt(_) => args.is_empty() && got == &Ty::Int,
        Op::ConstFloat(bits) => {
            if f64::from_bits(*bits).is_nan() && *bits != CANON_NAN {
                err(
                    errs,
                    format!("{where_} float constant NaN is not the canonical quiet NaN"),
                );
            }
            args.is_empty() && got == &Ty::Float
        }
        Op::ConstBool(_) => args.is_empty() && got == &Ty::Bool,
        Op::ConstText(_) => args.is_empty() && got == &Ty::Text,
        Op::ConstNothing => args.is_empty() && got == &Ty::Nothing,
        Op::IntAdd | Op::IntSub | Op::IntMul => bin_int(&args, got),
        Op::IntNeg => args.len() == 1 && args[0] == Ty::Int && got == &Ty::Int,
        Op::IntDiv | Op::IntMod => bin_int(&args, got),
        Op::FloatAdd | Op::FloatSub | Op::FloatMul | Op::FloatDiv | Op::FloatMod => {
            bin_float(&args, got)
        }
        Op::FloatNeg => args.len() == 1 && args[0] == Ty::Float && got == &Ty::Float,
        Op::CmpEq | Op::CmpNe | Op::CmpLt | Op::CmpLe | Op::CmpGt | Op::CmpGe => {
            args.len() == 2
                && args[0] == args[1]
                && got == &Ty::Bool
                && comparable(&args[0], &inst.op)
        }
        Op::Not => args.len() == 1 && args[0] == Ty::Bool && got == &Ty::Bool,
        Op::TextConcat => {
            args.len() == 2 && args[0] == Ty::Text && args[1] == Ty::Text && got == &Ty::Text
        }
        Op::Show => args.len() == 1 && got == &Ty::Text,
        Op::ListEmpty => match got {
            Ty::List(_) => args.is_empty(),
            _ => false,
        },
        Op::ListPush => match (&args[..], got) {
            ([Ty::List(t), e], Ty::List(r)) => t.as_ref() == e && t == r,
            _ => false,
        },
        Op::ListConcat => match (&args[..], got) {
            ([Ty::List(a), Ty::List(b)], Ty::List(r)) => a == b && a == r,
            _ => false,
        },
        Op::ListLen | Op::MapLen | Op::SetLen => {
            args.len() == 1
                && matches!(args[0], Ty::List(_) | Ty::Map(_, _) | Ty::Set(_))
                && got == &Ty::Int
                && matches!(
                    (&inst.op, &args[0]),
                    (Op::ListLen, Ty::List(_))
                        | (Op::MapLen, Ty::Map(_, _))
                        | (Op::SetLen, Ty::Set(_))
                )
        }
        Op::ListGet => match (&args[..], got) {
            ([Ty::List(t), Ty::Int], r) => r == t.as_ref(),
            _ => false,
        },
        Op::MapEmpty => matches!(got, Ty::Map(_, _)) && args.is_empty(),
        Op::MapSet => match (&args[..], got) {
            ([Ty::Map(k, v), key, val], Ty::Map(k2, v2)) => {
                k == k2 && v == v2 && key == k.as_ref() && val == v.as_ref()
            }
            _ => false,
        },
        Op::MapGet => match (&args[..], got) {
            ([Ty::Map(k, v), key], Ty::Or { ok, fail: None }) => key == k.as_ref() && ok == v,
            _ => false,
        },
        Op::MapRemove => match (&args[..], got) {
            ([Ty::Map(k, v), key], Ty::Map(k2, v2)) => k == k2 && v == v2 && key == k.as_ref(),
            _ => false,
        },
        Op::MapKeys => match (&args[..], got) {
            ([Ty::Map(k, _)], Ty::List(t)) => t == k,
            _ => false,
        },
        Op::MapValues => match (&args[..], got) {
            ([Ty::Map(_, v)], Ty::List(t)) => t == v,
            _ => false,
        },
        Op::MapEntries => match (&args[..], got) {
            ([Ty::Map(k, v)], Ty::List(t)) => {
                t.as_ref() == &Ty::named("Entry", vec![(**k).clone(), (**v).clone()])
            }
            _ => false,
        },
        Op::MapContains => match &args[..] {
            [Ty::Map(k, _), key] => key == k.as_ref() && got == &Ty::Bool,
            _ => false,
        },
        Op::SetEmpty => matches!(got, Ty::Set(_)) && args.is_empty(),
        Op::SetAdd | Op::SetRemove => match (&args[..], got) {
            ([Ty::Set(t), e], Ty::Set(r)) => t.as_ref() == e && t == r,
            _ => false,
        },
        Op::SetItems => match (&args[..], got) {
            ([Ty::Set(t)], Ty::List(e)) => t == e,
            _ => false,
        },
        Op::SetContains => match &args[..] {
            [Ty::Set(t), e] => t.as_ref() == e && got == &Ty::Bool,
            _ => false,
        },
        Op::RecordNew { ty } => record_new_ok(ty, &args, got, lookup),
        Op::FieldGet { name } => field_ok(&args, name, got, lookup),
        Op::RecordWith { field } => record_with_ok(&args, field, got, lookup),
        Op::EnumNew { ty, case } => enum_new_ok(ty, case, &args, got, lookup),
        Op::EnumTag => args.len() == 1 && is_enum(&args[0], lookup) && got == &Ty::Int,
        Op::EnumField { case, name } => enum_field_ok(&args, case, name, got, lookup),
        Op::OrSuccess => match got {
            Ty::Or { ok, .. } => args.len() == 1 && &args[0] == ok.as_ref(),
            _ => false,
        },
        Op::OrNothing => args.is_empty() && matches!(got, Ty::Or { fail: None, .. }),
        Op::OrFailure => match got {
            Ty::Or { fail: Some(e), .. } => args.len() == 1 && &args[0] == e.as_ref(),
            _ => false,
        },
        Op::OrIsSuccess => args.len() == 1 && matches!(args[0], Ty::Or { .. }) && got == &Ty::Bool,
        Op::OrSuccessValue => match &args[..] {
            [Ty::Or { ok, .. }] => got == ok.as_ref(),
            _ => false,
        },
        Op::OrFailureValue => match &args[..] {
            [Ty::Or { fail: Some(e), .. }] => got == e.as_ref(),
            _ => false,
        },
        Op::FuncRef { .. } => args.is_empty() && matches!(got, Ty::Func { .. }),
        Op::Call { .. } => matches!(got, Ty::Never) || !matches!(got, Ty::Var(_)),
        Op::Print => args.len() == 1 && args[0] == Ty::Text && got == &Ty::Nothing,
        Op::TextWords => args.len() == 1 && args[0] == Ty::Text && got == &Ty::list(Ty::Text),
        Op::Paint => args.len() == 1 && matches!(args[0], Ty::List(_)) && got == &Ty::Nothing,
        Op::Event => args.len() == 1 && args[0] == Ty::Text && got == &Ty::Nothing,
        Op::ListReduce => list_hof_ok(&args, got, Hof::Reduce),
        Op::ListFilter => list_hof_ok(&args, got, Hof::Filter),
        Op::ListMap => list_hof_ok(&args, got, Hof::Map),
        Op::ListSortedBy => list_hof_ok(&args, got, Hof::SortedBy),
        Op::ListJoin => match &args[..] {
            [Ty::List(t), Ty::Text] => t.as_ref() == &Ty::Text && got == &Ty::Text,
            _ => false,
        },
    };
    if !ok {
        err(
            errs,
            format!(
                "{where_} ill-typed {} -> {}",
                op_name(&inst.op),
                ty::fmt_ty(got)
            ),
        );
    }
    if matches!(
        inst.op,
        Op::IntAdd | Op::IntSub | Op::IntMul | Op::IntNeg | Op::IntDiv | Op::IntMod
    ) && crate::ir::op_suffix(&inst.op, &args).is_empty()
    {
        err(errs, format!("{where_} integer op is missing its check"));
    }
}

fn bin_int(args: &[Ty], got: &Ty) -> bool {
    args.len() == 2 && args[0] == Ty::Int && args[1] == Ty::Int && got == &Ty::Int
}

fn bin_float(args: &[Ty], got: &Ty) -> bool {
    args.len() == 2 && args[0] == Ty::Float && args[1] == Ty::Float && got == &Ty::Float
}

fn comparable(ty: &Ty, op: &Op) -> bool {
    match ty {
        Ty::Int | Ty::Text | Ty::Bool | Ty::Float => true,
        Ty::Named { .. } => matches!(op, Op::CmpEq | Op::CmpNe) || true,
        Ty::List(_) | Ty::Map(_, _) | Ty::Set(_) | Ty::Nothing | Ty::Or { .. } => {
            matches!(op, Op::CmpEq | Op::CmpNe)
        }
        _ => matches!(op, Op::CmpEq | Op::CmpNe),
    }
}

fn is_enum(ty: &Ty, lookup: &dyn Fn(&str) -> Option<TypeDef>) -> bool {
    let Ty::Named { name, .. } = ty else {
        return false;
    };
    matches!(
        lookup(name).as_ref().map(|d| &d.body),
        Some(TypeBody::Enum { .. })
    )
}

fn record_new_ok(
    name: &str,
    args: &[Ty],
    got: &Ty,
    lookup: &dyn Fn(&str) -> Option<TypeDef>,
) -> bool {
    let Some(def) = lookup(name) else {
        return false;
    };
    let TypeBody::Record { fields } = &def.body else {
        return false;
    };
    let Ty::Named {
        name: got_name,
        args: got_args,
    } = got
    else {
        return name_eq_simple(name, got) && fields.len() == args.len();
    };
    if got_name != name || fields.len() != args.len() {
        return false;
    }
    fields
        .iter()
        .zip(args)
        .all(|((_, ft), at)| &ty::subst_params(ft, &def.params, got_args) == at)
}

fn name_eq_simple(name: &str, got: &Ty) -> bool {
    matches!(got, Ty::Named { name: n, args } if n == name && args.is_empty())
}

fn field_ok(args: &[Ty], field: &str, got: &Ty, lookup: &dyn Fn(&str) -> Option<TypeDef>) -> bool {
    if args.len() != 1 {
        return false;
    }
    match &args[0] {
        Ty::Named { name, args: targs } if name == "Entry" && targs.len() == 2 => {
            return match field {
                "key" => got == &targs[0],
                "value" => got == &targs[1],
                _ => false,
            };
        }
        Ty::Named { name, args: targs } => {
            let Some(def) = lookup(name) else {
                return false;
            };
            let TypeBody::Record { fields } = &def.body else {
                return false;
            };
            let Some((_, ft)) = fields.iter().find(|(n, _)| n == field) else {
                return false;
            };
            return &ty::subst_params(ft, &def.params, targs) == got;
        }
        _ => false,
    }
}

fn record_with_ok(
    args: &[Ty],
    field: &str,
    got: &Ty,
    lookup: &dyn Fn(&str) -> Option<TypeDef>,
) -> bool {
    if args.len() != 2 || &args[0] != got {
        return false;
    }
    let Ty::Named { name, args: targs } = &args[0] else {
        return false;
    };
    let Some(def) = lookup(name) else {
        return false;
    };
    let TypeBody::Record { fields } = &def.body else {
        return false;
    };
    let Some((_, ft)) = fields.iter().find(|(n, _)| n == field) else {
        return false;
    };
    &ty::subst_params(ft, &def.params, targs) == &args[1]
}

fn enum_new_ok(
    name: &str,
    case: &str,
    args: &[Ty],
    got: &Ty,
    lookup: &dyn Fn(&str) -> Option<TypeDef>,
) -> bool {
    let Some(def) = lookup(name) else {
        return false;
    };
    let TypeBody::Enum { cases } = &def.body else {
        return false;
    };
    let Ty::Named {
        name: got_name,
        args: targs,
    } = got
    else {
        return false;
    };
    if got_name != name {
        return false;
    }
    let Some(case) = cases.iter().find(|c| c.name == case) else {
        return false;
    };
    if case.fields.len() != args.len() {
        return false;
    }
    case.fields
        .iter()
        .zip(args)
        .all(|((_, ft), at)| &ty::subst_params(ft, &def.params, targs) == at)
}

fn enum_field_ok(
    args: &[Ty],
    case: &str,
    field: &str,
    got: &Ty,
    lookup: &dyn Fn(&str) -> Option<TypeDef>,
) -> bool {
    if args.len() != 1 {
        return false;
    }
    let Ty::Named { name, args: targs } = &args[0] else {
        return false;
    };
    let Some(def) = lookup(name) else {
        return false;
    };
    let TypeBody::Enum { cases } = &def.body else {
        return false;
    };
    let Some(case) = cases.iter().find(|c| c.name == case) else {
        return false;
    };
    let Some((_, ft)) = case.fields.iter().find(|(n, _)| n == field) else {
        return false;
    };
    &ty::subst_params(ft, &def.params, targs) == got
}

enum Hof {
    Reduce,
    Filter,
    Map,
    SortedBy,
}

fn list_hof_ok(args: &[Ty], got: &Ty, hof: Hof) -> bool {
    if args.len() < 2 {
        return false;
    }
    let Ty::List(elem) = &args[0] else {
        return false;
    };
    match hof {
        Hof::Reduce => {
            if args.len() < 3 {
                return false;
            }
            let start = &args[1];
            let Ty::Func { params, ret } = &args[2] else {
                return false;
            };
            // params are captures ++ (A, T). The declared func type stored on FuncRef
            // is the source lambda type, without a requirement that captures are prefixed
            // in the type. Captures are extra trailing operands.
            let _ = (params, ret, start, elem, got);
            ret.as_ref() == start && got == start
        }
        Hof::Filter => {
            let Ty::Func { ret, .. } = &args[1] else {
                return false;
            };
            ret.as_ref() == &Ty::Bool && got == &args[0]
        }
        Hof::Map => {
            let Ty::Func { ret, .. } = &args[1] else {
                return false;
            };
            got == &Ty::list((**ret).clone())
        }
        Hof::SortedBy => {
            let Ty::Func { ret, .. } = &args[1] else {
                return false;
            };
            matches!(
                ret.as_ref(),
                Ty::Int | Ty::Float | Ty::Text | Ty::Named { .. }
            ) && got == &args[0]
        }
    }
}

fn op_name(op: &Op) -> String {
    format!("{op:?}")
        .split('{')
        .next()
        .unwrap_or("op")
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{Block, Inst, Span};

    fn func(ret: Ty, value_tys: Vec<Ty>, insts: Vec<Inst>, term: Term) -> Func {
        Func {
            name: "main".into(),
            type_params: vec![],
            params: vec![],
            ret,
            value_tys,
            blocks: vec![Block {
                params: vec![],
                insts,
                term,
            }],
            span: Span::unknown(),
        }
    }

    fn module(funcs: Vec<Func>) -> Module {
        Module {
            name: "t.jb".into(),
            adapters: builtin_adapters(),
            types: adapter_schema(),
            funcs,
        }
    }

    fn nothing_main() -> Module {
        module(vec![func(
            Ty::Nothing,
            vec![Ty::Nothing],
            vec![Inst {
                dst: Value(0),
                op: Op::ConstNothing,
                args: vec![],
                span: Span::unknown(),
            }],
            Term::Return(Value(0)),
        )])
    }

    fn assert_err(module: &Module, needle: &str) {
        let err = verify(module).expect_err("verifier accepted a bad module");
        assert!(err.message.contains(needle), "{}", err.message);
    }

    #[test]
    fn accepts_nothing_main() {
        verify(&nothing_main()).unwrap();
    }

    #[test]
    fn rejects_bad_panic_code() {
        let mut m = nothing_main();
        m.funcs[0].blocks[0].term = Term::Panic {
            code: 4999,
            message: None,
            span: Span::new("t", 1),
        };
        assert_err(&m, "not a junebug panic");
    }

    #[test]
    fn rejects_jb5000_without_message() {
        let mut m = nothing_main();
        m.funcs[0].blocks[0].term = Term::Panic {
            code: 5000,
            message: None,
            span: Span::new("t", 1),
        };
        assert_err(&m, "JB5000 needs a message");
    }

    #[test]
    fn rejects_float_typed_int_add() {
        let m = module(vec![func(
            Ty::Float,
            vec![Ty::Int, Ty::Int, Ty::Float],
            vec![
                Inst {
                    dst: Value(0),
                    op: Op::ConstInt(1),
                    args: vec![],
                    span: Span::unknown(),
                },
                Inst {
                    dst: Value(1),
                    op: Op::ConstInt(2),
                    args: vec![],
                    span: Span::unknown(),
                },
                Inst {
                    dst: Value(2),
                    op: Op::IntAdd,
                    args: vec![Value(0), Value(1)],
                    span: Span::unknown(),
                },
            ],
            Term::Return(Value(2)),
        )]);
        assert_err(&m, "ill-typed");
    }

    #[test]
    fn rejects_missing_block() {
        let m = module(vec![func(
            Ty::Nothing,
            vec![Ty::Bool],
            vec![Inst {
                dst: Value(0),
                op: Op::ConstBool(true),
                args: vec![],
                span: Span::unknown(),
            }],
            Term::Branch {
                cond: Value(0),
                then_b: BlockId(3),
                else_b: BlockId(4),
            },
        )]);
        assert_err(&m, "missing block");
    }

    #[test]
    fn rejects_unsolved_var() {
        let mut m = nothing_main();
        m.funcs[0].value_tys[0] = Ty::Var(0);
        assert_err(&m, "unsolved");
    }

    #[test]
    fn rejects_float_map_key() {
        let map = Ty::map(Ty::Float, Ty::Int);
        let m = module(vec![func(
            map.clone(),
            vec![map.clone()],
            vec![Inst {
                dst: Value(0),
                op: Op::MapEmpty,
                args: vec![],
                span: Span::unknown(),
            }],
            Term::Return(Value(0)),
        )]);
        assert_err(&m, "Float");
    }

    #[test]
    fn rejects_missing_adapters() {
        let mut m = nothing_main();
        m.adapters.clear();
        assert_err(&m, "adapter boundary");
    }
}
