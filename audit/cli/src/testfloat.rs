//! Berkeley TestFloat 3e vectors against the IEEE reading, not against the spec.
//! `f64_rem` is IEEE remainder. Rust `%` is truncating and takes the dividend's sign.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

use junebug_eval::{ieee_eq, ieee_f64, ieee_ordered};

pub struct TfOp {
    pub op: String,
    pub lines: u64,
    pub equal: u64,
    pub both_nan_payload: u64,
    pub mismatch: u64,
    pub note: String,
}

pub fn available(bin: &Path) -> bool {
    bin.is_file()
}

pub fn run(bin: &Path) -> Vec<TfOp> {
    let mut out = Vec::new();
    for op in ["f64_add", "f64_sub", "f64_mul", "f64_div"] {
        out.push(arith(bin, op));
    }
    out.push(rem(bin));
    out.push(cmp_bool(bin, "f64_eq", "eq"));
    out.push(cmp_bool(bin, "f64_lt", "lt"));
    out
}

fn spawn(bin: &Path, op: &str) -> std::process::Child {
    Command::new(bin)
        .args(["-level", "1", op])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap_or_else(|e| panic!("testfloat_gen {op}: {e}"))
}

fn arith(bin: &Path, op: &str) -> TfOp {
    let name = match op {
        "f64_add" => "add",
        "f64_sub" => "sub",
        "f64_mul" => "mul",
        "f64_div" => "div",
        _ => unreachable!(),
    };
    let child = spawn(bin, op);
    let mut row = TfOp {
        op: op.to_string(),
        lines: 0,
        equal: 0,
        both_nan_payload: 0,
        mismatch: 0,
        note: "host IEEE op (the float-arith reading) versus SoftFloat bits".into(),
    };
    let reader = BufReader::new(child.stdout.expect("stdout"));
    for line in reader.lines() {
        let line = line.expect("line");
        let mut p = line.split_whitespace();
        let Some(a) = p.next().and_then(hex) else { continue };
        let Some(b) = p.next().and_then(hex) else { continue };
        let Some(exp) = p.next().and_then(hex) else { continue };
        row.lines += 1;
        let host = ieee_f64(name, a, b).expect("op");
        if host == exp {
            row.equal += 1;
        } else if nan(host) && nan(exp) {
            row.both_nan_payload += 1;
        } else {
            row.mismatch += 1;
        }
    }
    row
}

fn rem(bin: &Path) -> TfOp {
    let child = spawn(bin, "f64_rem");
    let mut row = TfOp {
        op: "f64_rem".into(),
        lines: 0,
        equal: 0,
        both_nan_payload: 0,
        mismatch: 0,
        note: "compared with Rust f64 %, which is not IEEE remainder. Mismatches are the float-mod evidence.".into(),
    };
    let reader = BufReader::new(child.stdout.expect("stdout"));
    for line in reader.lines() {
        let line = line.expect("line");
        let mut p = line.split_whitespace();
        let Some(a) = p.next().and_then(hex) else { continue };
        let Some(b) = p.next().and_then(hex) else { continue };
        let Some(exp) = p.next().and_then(hex) else { continue };
        row.lines += 1;
        let host = (f64::from_bits(a) % f64::from_bits(b)).to_bits();
        if host == exp {
            row.equal += 1;
        } else if nan(host) && nan(exp) {
            row.both_nan_payload += 1;
        } else {
            row.mismatch += 1;
        }
    }
    row
}

fn cmp_bool(bin: &Path, op: &str, kind: &str) -> TfOp {
    let child = spawn(bin, op);
    let mut row = TfOp {
        op: op.to_string(),
        lines: 0,
        equal: 0,
        both_nan_payload: 0,
        mismatch: 0,
        note: if kind == "eq" {
            "spec `is` / IEEE equality versus SoftFloat f64_eq".into()
        } else {
            "IEEE `<` reading (float-cmp gap) versus SoftFloat f64_lt. Not a spec result.".into()
        },
    };
    let reader = BufReader::new(child.stdout.expect("stdout"));
    for line in reader.lines() {
        let line = line.expect("line");
        let mut p = line.split_whitespace();
        let Some(a) = p.next().and_then(hex) else { continue };
        let Some(b) = p.next().and_then(hex) else { continue };
        let Some(bit) = p.next() else { continue };
        let expected = bit == "1";
        row.lines += 1;
        let host = if kind == "eq" {
            ieee_eq(a, b)
        } else {
            ieee_ordered("lt", a, b).expect("lt")
        };
        if host == expected {
            row.equal += 1;
        } else {
            row.mismatch += 1;
        }
    }
    row
}

fn hex(s: &str) -> Option<u64> {
    u64::from_str_radix(s, 16).ok()
}

fn nan(bits: u64) -> bool {
    f64::from_bits(bits).is_nan()
}
