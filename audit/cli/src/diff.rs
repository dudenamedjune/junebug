//! Same inputs through the spec evaluator, Rust checked ops, and wasmtime.
//! Categories are the result. Overflow is not forced to agree.

use junebug_eval::eval::{int_add, int_div, int_mod, int_mul, int_neg, int_sub};
use junebug_eval::{ieee_eq, ieee_f64, ieee_ordered, SpecResult, Value};
use wasmtime::{Engine, Instance, Module, Store, Val};

pub struct IntOp {
    pub name: &'static str,
    pub cases: u64,
    pub agree_value: u64,
    pub agree_panic_trap: u64,
    pub spec_panic_wasm_wrap: u64,
    pub spec_open_wasm_value: u64,
    pub spec_open_wasm_trap: u64,
    pub disagree: u64,
}

pub struct FloatOp {
    pub name: &'static str,
    pub cases: u64,
    pub bit_equal: u64,
    pub both_nan_payload: u64,
    pub mismatch: u64,
}

pub struct BoolOp {
    pub name: &'static str,
    pub cases: u64,
    pub agree: u64,
    pub disagree: u64,
}

pub struct DiffReport {
    pub int_ops: Vec<IntOp>,
    pub float_ops: Vec<FloatOp>,
    pub bool_ops: Vec<BoolOp>,
    pub corners: Vec<String>,
}

const WAT: &str = r#"
(module
  (func (export "add") (param i64 i64) (result i64) local.get 0 local.get 1 i64.add)
  (func (export "sub") (param i64 i64) (result i64) local.get 0 local.get 1 i64.sub)
  (func (export "mul") (param i64 i64) (result i64) local.get 0 local.get 1 i64.mul)
  (func (export "div_s") (param i64 i64) (result i64) local.get 0 local.get 1 i64.div_s)
  (func (export "rem_s") (param i64 i64) (result i64) local.get 0 local.get 1 i64.rem_s)
  (func (export "neg") (param i64) (result i64) (i64.sub (i64.const 0) (local.get 0)))
  (func (export "fadd") (param f64 f64) (result f64) local.get 0 local.get 1 f64.add)
  (func (export "fsub") (param f64 f64) (result f64) local.get 0 local.get 1 f64.sub)
  (func (export "fmul") (param f64 f64) (result f64) local.get 0 local.get 1 f64.mul)
  (func (export "fdiv") (param f64 f64) (result f64) local.get 0 local.get 1 f64.div)
  (func (export "fneg") (param f64) (result f64) local.get 0 f64.neg)
  (func (export "feq") (param f64 f64) (result i32) local.get 0 local.get 1 f64.eq)
  (func (export "flt") (param f64 f64) (result i32) local.get 0 local.get 1 f64.lt)
  (func (export "fle") (param f64 f64) (result i32) local.get 0 local.get 1 f64.le)
  (func (export "fgt") (param f64 f64) (result i32) local.get 0 local.get 1 f64.gt)
  (func (export "fge") (param f64 f64) (result i32) local.get 0 local.get 1 f64.ge)
)
"#;

pub fn run() -> DiffReport {
    let engine = Engine::default();
    let mut store = Store::new(&engine, ());
    let module = Module::new(&engine, WAT).expect("diff module");
    let instance = Instance::new(&mut store, &module, &[]).expect("diff instance");

    let ints = interesting_ints();
    let mut int_ops = Vec::new();
    for (name, spec) in [
        ("add", bin(int_add) as fn(i64, i64) -> SpecResult),
        ("sub", bin(int_sub)),
        ("mul", bin(int_mul)),
        ("div", bin(int_div)),
        ("mod", bin(int_mod)),
    ] {
        let export = if name == "div" {
            "div_s"
        } else if name == "mod" {
            "rem_s"
        } else {
            name
        };
        int_ops.push(diff_int(&mut store, &instance, export, name, spec, &ints));
    }
    int_ops.push(diff_neg(&mut store, &instance, &ints));

    let floats = interesting_floats();
    let mut float_ops = Vec::new();
    for (name, export) in [
        ("add", "fadd"),
        ("sub", "fsub"),
        ("mul", "fmul"),
        ("div", "fdiv"),
    ] {
        float_ops.push(diff_float(&mut store, &instance, export, name, &floats));
    }
    float_ops.push(diff_fneg(&mut store, &instance, &floats));

    let mut bool_ops = Vec::new();
    bool_ops.push(diff_feq(&mut store, &instance, &floats));
    for op in ["lt", "le", "gt", "ge"] {
        bool_ops.push(diff_fcmp(&mut store, &instance, op, &floats));
    }

    let corners = corners(&mut store, &instance);
    DiffReport {
        int_ops,
        float_ops,
        bool_ops,
        corners,
    }
}

fn bin(f: fn(i64, i64) -> SpecResult) -> fn(i64, i64) -> SpecResult {
    f
}

fn interesting_ints() -> Vec<i64> {
    vec![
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
    ]
}

fn interesting_floats() -> Vec<u64> {
    let mut v = vec![
        0.0f64.to_bits(),
        (-0.0f64).to_bits(),
        1.0f64.to_bits(),
        (-1.0f64).to_bits(),
        f64::INFINITY.to_bits(),
        f64::NEG_INFINITY.to_bits(),
        f64::NAN.to_bits(),
        0x7ff8_0000_0000_0001,
        0xfff8_0000_0000_0000,
        f64::MIN.to_bits(),
        f64::MAX.to_bits(),
        f64::MIN_POSITIVE.to_bits(),
        1.5f64.to_bits(),
        (-2.5f64).to_bits(),
    ];
    v.sort_unstable();
    v.dedup();
    v
}

fn call_i64(store: &mut Store<()>, instance: &Instance, name: &str, args: &[Val]) -> Result<i64, String> {
    let func = instance.get_func(&mut *store, name).expect(name);
    let mut out = [Val::I64(0)];
    func.call(&mut *store, args, &mut out).map_err(|e| trap_text(&e))?;
    match out[0] {
        Val::I64(v) => Ok(v),
        _ => Err("not i64".into()),
    }
}

fn trap_text(err: &wasmtime::Error) -> String {
    if let Some(trap) = err.root_cause().downcast_ref::<wasmtime::Trap>() {
        trap.to_string()
    } else {
        err.to_string()
    }
}

fn call_f64(store: &mut Store<()>, instance: &Instance, name: &str, args: &[Val]) -> Result<u64, String> {
    let func = instance.get_func(&mut *store, name).expect(name);
    let mut out = [Val::F64(0)];
    func.call(&mut *store, args, &mut out).map_err(|e| e.to_string())?;
    match out[0] {
        Val::F64(v) => Ok(v),
        _ => Err("not f64".into()),
    }
}

fn call_i32(store: &mut Store<()>, instance: &Instance, name: &str, args: &[Val]) -> Result<i32, String> {
    let func = instance.get_func(&mut *store, name).expect(name);
    let mut out = [Val::I32(0)];
    func.call(&mut *store, args, &mut out).map_err(|e| e.to_string())?;
    match out[0] {
        Val::I32(v) => Ok(v),
        _ => Err("not i32".into()),
    }
}

fn tally_int(spec: &SpecResult, wasm: Result<i64, String>, row: &mut IntOp) {
    row.cases += 1;
    match spec {
        SpecResult::Value(Value::Int(v)) => match wasm {
            Ok(w) if w == *v => row.agree_value += 1,
            _ => row.disagree += 1,
        },
        SpecResult::Panic { .. } => match wasm {
            Err(_) => row.agree_panic_trap += 1,
            Ok(_) => row.spec_panic_wasm_wrap += 1,
        },
        SpecResult::Open { .. } => match wasm {
            Ok(_) => row.spec_open_wasm_value += 1,
            Err(_) => row.spec_open_wasm_trap += 1,
        },
        SpecResult::Compile { .. } | SpecResult::Value(_) => row.disagree += 1,
    }
}

fn diff_int(
    store: &mut Store<()>,
    instance: &Instance,
    export: &str,
    name: &'static str,
    spec: fn(i64, i64) -> SpecResult,
    ints: &[i64],
) -> IntOp {
    let mut row = IntOp {
        name,
        cases: 0,
        agree_value: 0,
        agree_panic_trap: 0,
        spec_panic_wasm_wrap: 0,
        spec_open_wasm_value: 0,
        spec_open_wasm_trap: 0,
        disagree: 0,
    };
    for &a in ints {
        for &b in ints {
            let wasm = call_i64(store, instance, export, &[Val::I64(a), Val::I64(b)]);
            tally_int(&spec(a, b), wasm, &mut row);
        }
    }
    row
}

fn diff_neg(store: &mut Store<()>, instance: &Instance, ints: &[i64]) -> IntOp {
    let mut row = IntOp {
        name: "neg",
        cases: 0,
        agree_value: 0,
        agree_panic_trap: 0,
        spec_panic_wasm_wrap: 0,
        spec_open_wasm_value: 0,
        spec_open_wasm_trap: 0,
        disagree: 0,
    };
    for &a in ints {
        let wasm = call_i64(store, instance, "neg", &[Val::I64(a)]);
        tally_int(&int_neg(a), wasm, &mut row);
    }
    row
}

fn diff_float(
    store: &mut Store<()>,
    instance: &Instance,
    export: &str,
    name: &'static str,
    bits: &[u64],
) -> FloatOp {
    let mut row = FloatOp { name, cases: 0, bit_equal: 0, both_nan_payload: 0, mismatch: 0 };
    for &a in bits {
        for &b in bits {
            row.cases += 1;
            let host = ieee_f64(name, a, b).expect("float op");
            match call_f64(store, instance, export, &[Val::F64(a), Val::F64(b)]) {
                Ok(w) if w == host => row.bit_equal += 1,
                Ok(w) if nan(w) && nan(host) => row.both_nan_payload += 1,
                _ => row.mismatch += 1,
            }
        }
    }
    row
}

fn diff_fneg(store: &mut Store<()>, instance: &Instance, bits: &[u64]) -> FloatOp {
    let mut row = FloatOp { name: "neg", cases: 0, bit_equal: 0, both_nan_payload: 0, mismatch: 0 };
    for &a in bits {
        row.cases += 1;
        let host = ieee_f64("neg", a, 0).expect("neg");
        match call_f64(store, instance, "fneg", &[Val::F64(a)]) {
            Ok(w) if w == host => row.bit_equal += 1,
            Ok(w) if nan(w) && nan(host) => row.both_nan_payload += 1,
            _ => row.mismatch += 1,
        }
    }
    row
}

fn diff_feq(store: &mut Store<()>, instance: &Instance, bits: &[u64]) -> BoolOp {
    let mut row = BoolOp { name: "is (f64.eq, spec §9.6)", cases: 0, agree: 0, disagree: 0 };
    for &a in bits {
        for &b in bits {
            row.cases += 1;
            let spec = ieee_eq(a, b);
            match call_i32(store, instance, "feq", &[Val::F64(a), Val::F64(b)]) {
                Ok(w) if (w != 0) == spec => row.agree += 1,
                _ => row.disagree += 1,
            }
        }
    }
    row
}

fn diff_fcmp(store: &mut Store<()>, instance: &Instance, op: &'static str, bits: &[u64]) -> BoolOp {
    let export = match op {
        "lt" => "flt",
        "le" => "fle",
        "gt" => "fgt",
        "ge" => "fge",
        _ => unreachable!(),
    };
    let mut row = BoolOp {
        name: op,
        cases: 0,
        agree: 0,
        disagree: 0,
    };
    for &a in bits {
        for &b in bits {
            row.cases += 1;
            let host = ieee_ordered(op, a, b).expect("cmp");
            match call_i32(store, instance, export, &[Val::F64(a), Val::F64(b)]) {
                Ok(w) if (w != 0) == host => row.agree += 1,
                _ => row.disagree += 1,
            }
        }
    }
    row
}

fn nan(bits: u64) -> bool {
    f64::from_bits(bits).is_nan()
}

fn show_spec(r: &SpecResult) -> String {
    match r {
        SpecResult::Value(Value::Int(v)) => format!("value {v}"),
        SpecResult::Panic { code } => format!("panic {code}"),
        SpecResult::Open { gap } => format!("open {gap}"),
        SpecResult::Compile { code } => format!("compile {code}"),
        SpecResult::Value(_) => "value".into(),
    }
}

fn corners(store: &mut Store<()>, instance: &Instance) -> Vec<String> {
    let mut lines = Vec::new();
    let pairs = [
        ("div_s", i64::MIN, -1i64, int_div(i64::MIN, -1)),
        ("rem_s", i64::MIN, -1, int_mod(i64::MIN, -1)),
        ("div_s", 1, 0, int_div(1, 0)),
        ("rem_s", 1, 0, int_mod(1, 0)),
        ("div_s", 5, -2, int_div(5, -2)),
        ("rem_s", 5, -2, int_mod(5, -2)),
        ("div_s", -5, 2, int_div(-5, 2)),
        ("rem_s", -5, 2, int_mod(-5, 2)),
        ("div_s", -5, -2, int_div(-5, -2)),
        ("rem_s", -5, -2, int_mod(-5, -2)),
        ("add", i64::MAX, 1, int_add(i64::MAX, 1)),
    ];
    for (op, a, b, spec) in pairs {
        let wasm = match call_i64(store, instance, op, &[Val::I64(a), Val::I64(b)]) {
            Ok(v) => format!("value {v}"),
            Err(e) => format!("trap ({})", first_line(&e)),
        };
        lines.push(format!("`{a} {op} {b}`: spec {}, wasmtime {wasm}", show_spec(&spec)));
    }
    let neg = match call_i64(store, instance, "neg", &[Val::I64(i64::MIN)]) {
        Ok(v) => format!("value {v}"),
        Err(e) => format!("trap ({})", first_line(&e)),
    };
    lines.push(format!(
        "`neg {}`: spec {}, wasmtime {neg}",
        i64::MIN,
        show_spec(&int_neg(i64::MIN))
    ));
    let nan = f64::NAN.to_bits();
    let neg0 = (-0.0f64).to_bits();
    let pos0 = 0.0f64.to_bits();
    let one = 1.0f64.to_bits();
    let feq = |store: &mut Store<()>, x: u64, y: u64| {
        call_i32(store, instance, "feq", &[Val::F64(x), Val::F64(y)]).map(|v| v != 0)
    };
    let flt = |store: &mut Store<()>, x: u64, y: u64| {
        call_i32(store, instance, "flt", &[Val::F64(x), Val::F64(y)]).map(|v| v != 0)
    };
    lines.push(format!(
        "`nan is nan`: spec {} (§9.6), wasmtime f64.eq {:?}",
        ieee_eq(nan, nan),
        feq(store, nan, nan)
    ));
    lines.push(format!(
        "`-0.0 is 0.0`: spec {} (§9.6), wasmtime f64.eq {:?}",
        ieee_eq(neg0, pos0),
        feq(store, neg0, pos0)
    ));
    lines.push(format!(
        "`nan < 1.0`: spec open (float-cmp); IEEE reading {}, wasmtime f64.lt {:?}",
        ieee_ordered("lt", nan, one).unwrap(),
        flt(store, nan, one)
    ));
    lines.push(format!(
        "`-0.0 < 0.0`: spec open (float-cmp); IEEE reading {}, wasmtime f64.lt {:?}",
        ieee_ordered("lt", neg0, pos0).unwrap(),
        flt(store, neg0, pos0)
    ));
    lines
}

fn first_line(s: &str) -> &str {
    s.lines().next().unwrap_or(s)
}
