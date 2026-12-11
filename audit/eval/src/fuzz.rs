//! Expression fuzzer. `fuzz_expr` is total: a panic here is a bug in the
//! evaluator, which is what cargo-fuzz and the in-process run both look for.
//! The checked properties are the division identity (where the spec decides)
//! and De Morgan on the English reading of `and` / `or` / `not`.

use crate::eval::{bool_and, bool_not, bool_or, identity_one, IdentityTally, SpecResult, Value};
use crate::expr::{parse_expr, BinOp, Expr};

pub fn fuzz_expr(data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    let _ = parse_expr(&text);

    if data.len() < 16 {
        return;
    }
    let a = i64::from_le_bytes(data[0..8].try_into().unwrap());
    let b = i64::from_le_bytes(data[8..16].try_into().unwrap());
    let mut tally = IdentityTally::default();
    identity_one(a, b, &mut tally);
    if tally.checked > tally.pass {
        panic!("identity failed for {a} and {b}");
    }
    if tally.i128_checked > tally.i128_pass {
        panic!("i128 identity failed for {a} and {b}");
    }

    let x = data[0] & 1 == 1;
    let y = data[1] & 1 == 1;
    let left = bool_not(bool_and(x, || y));
    let right = bool_or(bool_not(x), || bool_not(y));
    if left != right {
        panic!("de morgan and");
    }
    let left = bool_not(bool_or(x, || y));
    let right = bool_and(bool_not(x), || bool_not(y));
    if left != right {
        panic!("de morgan or");
    }

    let mut hit = false;
    let _ = bool_and(false, || {
        hit = true;
        true
    });
    if hit {
        panic!("and evaluated the right side");
    }
    hit = false;
    let _ = bool_or(true, || {
        hit = true;
        false
    });
    if hit {
        panic!("or evaluated the right side");
    }

    let mut i = 16.min(data.len());
    let expr = decode(data, &mut i, 4);
    let _ = eval_expr(&expr);
}

fn eval_expr(e: &Expr) -> SpecResult {
    match e {
        Expr::Int(n) => SpecResult::Value(Value::Int(*n)),
        Expr::Bool(b) => SpecResult::Value(Value::Bool(*b)),
        Expr::Nothing => SpecResult::Value(Value::Nothing),
        Expr::Name(_) => SpecResult::Compile { code: "JB2005" },
        Expr::Not(x) => match eval_expr(x) {
            SpecResult::Value(Value::Bool(b)) => SpecResult::Value(Value::Bool(!b)),
            SpecResult::Value(_) => SpecResult::Open { gap: "bool-operand" },
            other => other,
        },
        Expr::Neg(x) => match eval_expr(x) {
            SpecResult::Value(Value::Int(n)) => crate::eval::int_neg(n),
            SpecResult::Value(_) => SpecResult::Compile { code: "JB2003" },
            other => other,
        },
        Expr::Try(x) => {
            let _ = eval_expr(x);
            SpecResult::Open { gap: "try-non-or" }
        }
        Expr::Fail(x) => {
            let _ = eval_expr(x);
            // §9.4 returns a failure of type Never. The fuzzer only checks that this does not panic.
            SpecResult::Open { gap: "fail-returns" }
        }
        Expr::Bin(op, l, r) => eval_bin(*op, eval_expr(l), eval_expr(r)),
    }
}

fn eval_bin(op: BinOp, l: SpecResult, r: SpecResult) -> SpecResult {
    match (&l, &r) {
        (SpecResult::Value(Value::Int(a)), SpecResult::Value(Value::Int(b))) => {
            let (a, b) = (*a, *b);
            match op {
                BinOp::Add => crate::eval::int_add(a, b),
                BinOp::Sub => crate::eval::int_sub(a, b),
                BinOp::Mul => crate::eval::int_mul(a, b),
                BinOp::Div => crate::eval::int_div(a, b),
                BinOp::Mod => crate::eval::int_mod(a, b),
                BinOp::Lt => SpecResult::Value(Value::Bool(a < b)),
                BinOp::Le => SpecResult::Value(Value::Bool(a <= b)),
                BinOp::Gt => SpecResult::Value(Value::Bool(a > b)),
                BinOp::Ge => SpecResult::Value(Value::Bool(a >= b)),
                BinOp::Is => SpecResult::Value(Value::Bool(a == b)),
                BinOp::IsNot => SpecResult::Value(Value::Bool(a != b)),
                BinOp::And | BinOp::Or | BinOp::OrElse => SpecResult::Open { gap: "bool-operand" },
            }
        }
        (SpecResult::Value(Value::Bool(a)), SpecResult::Value(Value::Bool(b))) => eval_bool(op, *a, *b),
        (SpecResult::Panic { code }, _) | (_, SpecResult::Panic { code }) => SpecResult::Panic { code },
        (SpecResult::Open { gap }, _) | (_, SpecResult::Open { gap }) => SpecResult::Open { gap },
        _ => SpecResult::Compile { code: "JB2003" },
    }
}

fn eval_bool(op: BinOp, a: bool, b: bool) -> SpecResult {
    let v = match op {
        BinOp::And => bool_and(a, || b),
        BinOp::Or => bool_or(a, || b),
        BinOp::Is => a == b,
        BinOp::IsNot => a != b,
        _ => return SpecResult::Compile { code: "JB2003" },
    };
    SpecResult::Value(Value::Bool(v))
}

fn decode(data: &[u8], i: &mut usize, depth: u8) -> Expr {
    if *i >= data.len() || depth == 0 {
        return Expr::Int(byte(data, i) as i64);
    }
    let tag = byte(data, i);
    match tag % 10 {
        0 | 1 => Expr::Int(i64::from(tag) - 5),
        2 => Expr::Bool(tag & 1 == 1),
        3 => Expr::Not(Box::new(decode(data, i, depth - 1))),
        4 => Expr::Neg(Box::new(decode(data, i, depth - 1))),
        5 => Expr::Try(Box::new(decode(data, i, depth - 1))),
        6 => Expr::Fail(Box::new(decode(data, i, depth - 1))),
        _ => {
            let op = match tag % 13 {
                0 => BinOp::Add,
                1 => BinOp::Sub,
                2 => BinOp::Mul,
                3 => BinOp::Div,
                4 => BinOp::Mod,
                5 => BinOp::And,
                6 => BinOp::Or,
                7 => BinOp::Lt,
                8 => BinOp::Le,
                9 => BinOp::Gt,
                10 => BinOp::Ge,
                11 => BinOp::Is,
                _ => BinOp::IsNot,
            };
            Expr::Bin(
                op,
                Box::new(decode(data, i, depth - 1)),
                Box::new(decode(data, i, depth - 1)),
            )
        }
    }
}

fn byte(data: &[u8], i: &mut usize) -> u8 {
    let b = data.get(*i).copied().unwrap_or(0);
    *i = i.saturating_add(1);
    b
}

/// Deterministic stand-in so `cargo test` exercises the same entry as libFuzzer.
pub fn inprocess(n: u64) -> u64 {
    let mut state = 0x1234_5678_9abc_defu64;
    for _ in 0..n {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let mut buf = [0u8; 24];
        buf[..8].copy_from_slice(&state.to_le_bytes());
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        buf[8..16].copy_from_slice(&state.to_le_bytes());
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        buf[16..].copy_from_slice(&state.to_le_bytes()[..8]);
        fuzz_expr(&buf);
    }
    n
}
