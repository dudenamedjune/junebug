//! Typed SSA IR.
//!
//! Blocks take parameters. A branch passes values with `jump`, which keeps the
//! IR free of a code-generator merge instruction.
//!
//! Checked integer ops carry their trap rules in the op itself.
//! Display prints those rules on the instruction so a reader can see them.

use crate::ty::{self, fmt_ty, Ty, TypeDef};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub file: String,
    pub line: u32,
    pub col: u32,
}

impl Span {
    pub fn new(file: impl Into<String>, line: u32) -> Self {
        Span {
            file: file.into(),
            line,
            col: 1,
        }
    }

    pub fn unknown() -> Self {
        Span {
            file: String::new(),
            line: 0,
            col: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Value(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlockId(pub u32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adapter {
    pub name: String,
    pub params: Vec<(String, Ty)>,
    pub ret: Ty,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    pub name: String,
    pub adapters: Vec<Adapter>,
    pub types: Vec<TypeDef>,
    pub funcs: Vec<Func>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Func {
    pub name: String,
    pub type_params: Vec<String>,
    pub params: Vec<(String, Ty)>,
    pub ret: Ty,
    /// `value_tys[v.0]` is the type of value `v`.
    pub value_tys: Vec<Ty>,
    pub blocks: Vec<Block>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub params: Vec<Value>,
    pub insts: Vec<Inst>,
    pub term: Term,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inst {
    pub dst: Value,
    pub op: Op,
    pub args: Vec<Value>,
    pub span: Span,
}

/// Every integer arithmetic op is the checked form.
/// There is no unchecked add, sub, mul, neg, div, or mod.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    ConstInt(i64),
    /// IEEE 754 binary64 bits. A NaN payload is the canonical quiet NaN.
    ConstFloat(u64),
    ConstBool(bool),
    ConstText(String),
    ConstNothing,
    /// Overflow traps JB5001.
    IntAdd,
    IntSub,
    IntMul,
    IntNeg,
    /// Divisor 0 traps JB5003. The minimum `Int` divided by `-1` traps JB5001.
    /// The divide itself is not performed in those cases.
    IntDiv,
    /// Divisor 0 traps JB5003. The minimum `Int` modulo `-1` is 0.
    /// The remainder instruction is not performed in those cases.
    IntMod,
    /// IEEE 754 binary64. No fast-math, no NaN flush, no infinity flush.
    FloatAdd,
    FloatSub,
    FloatMul,
    FloatDiv,
    FloatNeg,
    /// Truncating remainder (`fmod_trunc`). NaN results use bits `0x7ff8000000000000`.
    FloatMod,
    /// `is`. Float equality is ordered: NaN is not equal to NaN, and `-0.0` is `0.0`.
    CmpEq,
    CmpNe,
    /// Ordered compares. A NaN operand makes the compare false.
    CmpLt,
    CmpLe,
    CmpGt,
    CmpGe,
    Not,
    TextConcat,
    /// `.description` for interpolation and `Describable`.
    Show,
    ListEmpty,
    ListPush,
    ListConcat,
    ListLen,
    /// Out of range traps JB5002.
    ListGet,
    MapEmpty,
    /// Replaces the value of a key that is already present and leaves that key where it is.
    MapSet,
    MapGet,
    /// Drops the key. A later set of that key appends.
    MapRemove,
    MapKeys,
    MapValues,
    MapEntries,
    MapLen,
    MapContains,
    SetEmpty,
    /// An element that is already present stays where it is.
    SetAdd,
    /// Drops the element. A later add of that element appends.
    SetRemove,
    SetItems,
    SetLen,
    SetContains,
    RecordNew {
        ty: String,
    },
    FieldGet {
        name: String,
    },
    RecordWith {
        field: String,
    },
    EnumNew {
        ty: String,
        case: String,
    },
    EnumTag,
    EnumField {
        case: String,
        name: String,
    },
    /// Wrap a success value. The destination type is the or-type.
    OrSuccess,
    /// The empty `nothing` arm. The destination type is `T or nothing`.
    OrNothing,
    /// Wrap a failure payload. The destination type is `T or E`.
    OrFailure,
    OrIsSuccess,
    OrSuccessValue,
    OrFailureValue,
    FuncRef {
        name: String,
    },
    Call {
        func: String,
    },
    /// `jb_print`. Effect. Result is `Nothing`.
    Print,
    /// `text.words`.
    TextWords,
    /// `jb_paint`. Present so a backend can name the adapter call.
    /// User programs do not emit it; the runtime does, from a `Node` list.
    Paint,
    /// `jb_event`. The adapter sends an action back as `Text`.
    Event,
    ListReduce,
    ListFilter,
    ListMap,
    ListSortedBy,
    ListJoin,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Term {
    Return(Value),
    Branch {
        cond: Value,
        then_b: BlockId,
        else_b: BlockId,
    },
    Jump {
        target: BlockId,
        args: Vec<Value>,
    },
    /// `code` is 5000, 5001, 5002, or 5003.
    /// 5000 carries the panic message. The others are the traps on checked ops.
    Panic {
        code: u16,
        message: Option<Value>,
        span: Span,
    },
}

pub fn builtin_adapters() -> Vec<Adapter> {
    let node = Ty::list(Ty::named("Node", vec![Ty::param("A")]));
    vec![
        Adapter {
            name: "jb_paint".into(),
            params: vec![("nodes".into(), node)],
            ret: Ty::Nothing,
        },
        Adapter {
            name: "jb_event".into(),
            params: vec![("event".into(), Ty::Text)],
            ret: Ty::Nothing,
        },
    ]
}

/// Canonical quiet NaN payload. Native and Wasm builds store this and no other NaN.
pub const CANON_NAN: u64 = 0x7ff8_0000_0000_0000;

pub fn op_suffix(op: &Op, arg_tys: &[Ty]) -> &'static str {
    let float_cmp = arg_tys.iter().any(|t| matches!(t, Ty::Float));
    let map_or_set = arg_tys
        .iter()
        .any(|t| matches!(t, Ty::Map(_, _) | Ty::Set(_)));
    match op {
        Op::IntAdd | Op::IntSub | Op::IntMul | Op::IntNeg => " ! overflow:JB5001",
        Op::IntDiv => " ! zero:JB5003 overflow:JB5001",
        Op::IntMod => " ! zero:JB5003 min/-1:0",
        Op::FloatAdd | Op::FloatSub | Op::FloatMul | Op::FloatDiv | Op::FloatNeg => " ! ieee",
        Op::FloatMod => " ! fmod_trunc canon_nan:0x7ff8000000000000",
        Op::CmpEq | Op::CmpNe if float_cmp => " ! float:ordered",
        Op::CmpLt | Op::CmpLe | Op::CmpGt | Op::CmpGe if float_cmp => " ! float:ordered",
        Op::CmpEq | Op::CmpNe if map_or_set => " ! struct order:ignored",
        Op::ListGet => " ! oob:JB5002",
        Op::MapEmpty | Op::MapKeys | Op::MapValues | Op::MapEntries => " ! order:insertion",
        Op::MapSet => " ! order:replace_in_place",
        Op::MapRemove => " ! order:remove_then_append",
        Op::MapGet | Op::MapContains | Op::MapLen => " ! order:stable",
        Op::SetEmpty | Op::SetItems => " ! order:insertion",
        Op::SetAdd => " ! order:add_keeps_place",
        Op::SetRemove => " ! order:remove_then_append",
        Op::SetContains | Op::SetLen => " ! order:stable",
        _ => "",
    }
}

impl Module {
    pub fn fmt_module(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("module {}\n", self.name));
        out.push_str(";\n");
        out.push_str("; checked Int: add, sub, mul, and neg trap JB5001 on overflow\n");
        out.push_str("; checked Int: divisor 0 traps JB5003 before any divide or remainder\n");
        out.push_str("; checked Int: minimum Int divided by -1 traps JB5001 and does not divide\n");
        out.push_str("; checked Int: minimum Int modulo -1 is 0 and does not take a remainder\n");
        out.push_str("; Float is IEEE 754 binary64 with no fast-math flags\n");
        out.push_str("; float mod truncates toward zero and stores one quiet NaN\n");
        out.push_str("; Map and Set walk in insertion order. `is` ignores that order\n");
        out.push_str("; jb_paint and jb_event are the adapter boundary, not language ffi\n");
        out.push_str("; the painted value is List of (Node of A). a backend encodes the list\n");
        out.push('\n');
        for a in &self.adapters {
            let ps = a
                .params
                .iter()
                .map(|(n, t)| format!("{n}: {}", fmt_ty(t)))
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(&format!(
                "adapter {}({ps}) gives {}\n",
                a.name,
                fmt_ty(&a.ret)
            ));
        }
        out.push('\n');
        for def in &self.types {
            out.push_str(&ty::fmt_typedef(def));
            out.push('\n');
        }
        for func in &self.funcs {
            out.push_str(&fmt_func(func));
            out.push('\n');
        }
        out
    }
}

fn fmt_func(func: &Func) -> String {
    let mut out = String::new();
    let ps = func
        .params
        .iter()
        .map(|(n, t)| format!("{n}: {}", fmt_ty(t)))
        .collect::<Vec<_>>()
        .join(", ");
    out.push_str(&format!(
        "fn {}({ps}) gives {} {{\n",
        func.name,
        fmt_ty(&func.ret)
    ));
    for (i, block) in func.blocks.iter().enumerate() {
        if block.params.is_empty() {
            out.push_str(&format!("b{i}:\n"));
        } else {
            let ps = block
                .params
                .iter()
                .map(|v| format!("{}: {}", fmt_val(*v), fmt_ty(&func.value_tys[v.0 as usize])))
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(&format!("b{i}({ps}):\n"));
        }
        for inst in &block.insts {
            out.push_str(&format!("  {}\n", fmt_inst(func, inst)));
        }
        out.push_str(&format!("  {}\n", fmt_term(&block.term)));
    }
    out.push_str("}\n");
    out
}

fn fmt_val(v: Value) -> String {
    format!("v{}", v.0)
}

fn fmt_inst(func: &Func, inst: &Inst) -> String {
    let ty = &func.value_tys[inst.dst.0 as usize];
    let args = inst
        .args
        .iter()
        .map(|v| fmt_val(*v))
        .collect::<Vec<_>>()
        .join(", ");
    let arg_tys: Vec<Ty> = inst
        .args
        .iter()
        .map(|v| func.value_tys[v.0 as usize].clone())
        .collect();
    let head = match &inst.op {
        Op::ConstInt(n) => format!("int {n}"),
        Op::ConstFloat(bits) => format!("float {}", fmt_f64(f64::from_bits(*bits))),
        Op::ConstBool(b) => format!("bool {b}"),
        Op::ConstText(s) => format!("text {}", quote(s)),
        Op::ConstNothing => "nothing".into(),
        Op::IntAdd => format!("int.add {args}"),
        Op::IntSub => format!("int.sub {args}"),
        Op::IntMul => format!("int.mul {args}"),
        Op::IntNeg => format!("int.neg {args}"),
        Op::IntDiv => format!("int.div {args}"),
        Op::IntMod => format!("int.mod {args}"),
        Op::FloatAdd => format!("float.add {args}"),
        Op::FloatSub => format!("float.sub {args}"),
        Op::FloatMul => format!("float.mul {args}"),
        Op::FloatDiv => format!("float.div {args}"),
        Op::FloatNeg => format!("float.neg {args}"),
        Op::FloatMod => format!("float.mod {args}"),
        Op::CmpEq => format!("cmp.eq {args}"),
        Op::CmpNe => format!("cmp.ne {args}"),
        Op::CmpLt => format!("cmp.lt {args}"),
        Op::CmpLe => format!("cmp.le {args}"),
        Op::CmpGt => format!("cmp.gt {args}"),
        Op::CmpGe => format!("cmp.ge {args}"),
        Op::Not => format!("not {args}"),
        Op::TextConcat => format!("text.concat {args}"),
        Op::Show => format!("show {args}"),
        Op::ListEmpty => "list.empty".into(),
        Op::ListPush => format!("list.push {args}"),
        Op::ListConcat => format!("list.concat {args}"),
        Op::ListLen => format!("list.len {args}"),
        Op::ListGet => format!("list.get {args}"),
        Op::MapEmpty => "map.empty".into(),
        Op::MapSet => format!("map.set {args}"),
        Op::MapGet => format!("map.get {args}"),
        Op::MapRemove => format!("map.remove {args}"),
        Op::MapKeys => format!("map.keys {args}"),
        Op::MapValues => format!("map.values {args}"),
        Op::MapEntries => format!("map.entries {args}"),
        Op::MapLen => format!("map.len {args}"),
        Op::MapContains => format!("map.contains {args}"),
        Op::SetEmpty => "set.empty".into(),
        Op::SetAdd => format!("set.add {args}"),
        Op::SetRemove => format!("set.remove {args}"),
        Op::SetItems => format!("set.items {args}"),
        Op::SetLen => format!("set.len {args}"),
        Op::SetContains => format!("set.contains {args}"),
        Op::RecordNew { ty } => format!("record.new {ty}({args})"),
        Op::FieldGet { name } => format!("field {args}.{name}"),
        Op::RecordWith { field } => format!("with {args} .{field}"),
        Op::EnumNew { ty, case } => {
            if args.is_empty() {
                format!("enum.new {ty}.{case}")
            } else {
                format!("enum.new {ty}.{case}({args})")
            }
        }
        Op::EnumTag => format!("enum.tag {args}"),
        Op::EnumField { case, name } => format!("enum.field {args} {case}.{name}"),
        Op::OrSuccess => format!("or.success {args}"),
        Op::OrNothing => "or.nothing".into(),
        Op::OrFailure => format!("or.failure {args}"),
        Op::OrIsSuccess => format!("or.is_success {args}"),
        Op::OrSuccessValue => format!("or.success_value {args}"),
        Op::OrFailureValue => format!("or.failure_value {args}"),
        Op::FuncRef { name } => format!("func @{name}"),
        Op::Call { func } => format!("call {func}({args})"),
        Op::Print => format!("call.rt jb_print({args})"),
        Op::TextWords => format!("call.rt jb_text_words({args})"),
        Op::Paint => format!("call.rt jb_paint({args})"),
        Op::Event => format!("call.rt jb_event({args})"),
        Op::ListReduce => format!("list.reduce {args}"),
        Op::ListFilter => format!("list.filter {args}"),
        Op::ListMap => format!("list.map {args}"),
        Op::ListSortedBy => format!("list.sorted_by {args}"),
        Op::ListJoin => format!("list.join {args}"),
    };
    let at = if inst.span.line > 0 {
        format!(" @{}", inst.span.line)
    } else {
        String::new()
    };
    format!(
        "{} = {head} -> {}{}{at}",
        fmt_val(inst.dst),
        fmt_ty(ty),
        op_suffix(&inst.op, &arg_tys)
    )
}

fn fmt_term(term: &Term) -> String {
    match term {
        Term::Return(v) => format!("return {}", fmt_val(*v)),
        Term::Branch {
            cond,
            then_b,
            else_b,
        } => {
            format!("branch {}, b{}, b{}", fmt_val(*cond), then_b.0, else_b.0)
        }
        Term::Jump { target, args } if args.is_empty() => format!("jump b{}", target.0),
        Term::Jump { target, args } => {
            let args = args
                .iter()
                .map(|v| fmt_val(*v))
                .collect::<Vec<_>>()
                .join(", ");
            format!("jump b{}({args})", target.0)
        }
        Term::Panic {
            code,
            message: None,
            ..
        } => format!("panic JB{code}"),
        Term::Panic {
            code,
            message: Some(v),
            ..
        } => format!("panic JB{code} {}", fmt_val(*v)),
    }
}

fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn fmt_f64(v: f64) -> String {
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

impl fmt::Display for Module {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.fmt_module())
    }
}
