//! Evaluator for the fragment the spec actually decides.
//! Open results are returned, not filled in. The IEEE float helpers are a
//! separate reading of the float-arith / float-cmp gaps, for the oracles.

use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    Bool(bool),
    Text(String),
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SpecResult {
    Value(Value),
    Panic { code: &'static str },
    Compile { code: &'static str },
    Open { gap: &'static str },
}

pub fn int_add(a: i64, b: i64) -> SpecResult {
    match a.checked_add(b) {
        Some(v) => SpecResult::Value(Value::Int(v)),
        None => SpecResult::Panic { code: "JB5001" },
    }
}

pub fn int_sub(a: i64, b: i64) -> SpecResult {
    match a.checked_sub(b) {
        Some(v) => SpecResult::Value(Value::Int(v)),
        None => SpecResult::Panic { code: "JB5001" },
    }
}

pub fn int_mul(a: i64, b: i64) -> SpecResult {
    match a.checked_mul(b) {
        Some(v) => SpecResult::Value(Value::Int(v)),
        None => SpecResult::Panic { code: "JB5001" },
    }
}

pub fn int_neg(a: i64) -> SpecResult {
    match a.checked_neg() {
        Some(v) => SpecResult::Value(Value::Int(v)),
        None => SpecResult::Panic { code: "JB5001" },
    }
}

/// Toward-zero division. Divisor 0 is JB5003. `Int.min / -1` is the int-div-min gap.
pub fn int_div(a: i64, b: i64) -> SpecResult {
    if b == 0 {
        return SpecResult::Panic { code: "JB5003" };
    }
    if a == i64::MIN && b == -1 {
        return SpecResult::Open { gap: "int-div-min" };
    }
    SpecResult::Value(Value::Int(a / b))
}

/// Sign of the dividend. `mod` 0 and `Int.min mod -1` stay open.
pub fn int_mod(a: i64, b: i64) -> SpecResult {
    if b == 0 {
        return SpecResult::Open { gap: "int-mod-zero" };
    }
    if a == i64::MIN && b == -1 {
        return SpecResult::Open { gap: "int-mod-min" };
    }
    SpecResult::Value(Value::Int(a % b))
}

pub fn int_cmp(a: i64, b: i64) -> Ordering {
    a.cmp(&b)
}

/// §9.6. NaN is not equal to NaN. -0.0 equals 0.0.
pub fn float_is(a: u64, b: u64) -> bool {
    f64::from_bits(a) == f64::from_bits(b)
}

pub fn text_add(a: &str, b: &str) -> String {
    let mut s = String::with_capacity(a.len() + b.len());
    s.push_str(a);
    s.push_str(b);
    s
}

/// Lexicographic Unicode scalar order. Rust `char` is a scalar value.
pub fn text_cmp(a: &str, b: &str) -> Ordering {
    a.chars().cmp(b.chars())
}

/// English boolean, with the usual short-circuit polarity (a gap, see grid).
/// `right` runs only when the left value does not decide the result.
pub fn bool_and(left: bool, right: impl FnOnce() -> bool) -> bool {
    if !left {
        false
    } else {
        right()
    }
}

pub fn bool_or(left: bool, right: impl FnOnce() -> bool) -> bool {
    if left {
        true
    } else {
        right()
    }
}

pub fn bool_not(v: bool) -> bool {
    !v
}

/// IEEE-754 binary64 reading of the float gaps. Not a spec result.
pub fn ieee_f64(op: &str, a: u64, b: u64) -> Option<u64> {
    let x = f64::from_bits(a);
    let y = f64::from_bits(b);
    let z = match op {
        "add" => x + y,
        "sub" => x - y,
        "mul" => x * y,
        "div" => x / y,
        "neg" => return Some((-x).to_bits()),
        _ => return None,
    };
    Some(z.to_bits())
}

pub fn ieee_eq(a: u64, b: u64) -> bool {
    float_is(a, b)
}

/// IEEE unordered compare: any NaN yields false. -0.0 and 0.0 compare equal, so `<` is false.
pub fn ieee_ordered(op: &str, a: u64, b: u64) -> Option<bool> {
    let x = f64::from_bits(a);
    let y = f64::from_bits(b);
    Some(match op {
        "lt" => x < y,
        "le" => x <= y,
        "gt" => x > y,
        "ge" => x >= y,
        _ => return None,
    })
}

/// Mathematical truncating identity in i128, including the inputs the spec leaves open.
pub fn i128_identity(a: i64, b: i64) -> Option<bool> {
    if b == 0 {
        return None;
    }
    let a = a as i128;
    let b = b as i128;
    let q = a / b;
    let r = a % b;
    Some(q * b + r == a)
}

#[derive(Clone, Debug, Default)]
pub struct IdentityTally {
    pub checked: u64,
    pub pass: u64,
    pub open: u64,
    pub panic_reconstruct: u64,
    pub i128_pass: u64,
    pub i128_checked: u64,
}

/// Where `/`, `mod`, `*` and `+` all return values, `a is (a / b) * b + a mod b`.
pub fn identity_one(a: i64, b: i64, tally: &mut IdentityTally) {
    if let Some(ok) = i128_identity(a, b) {
        tally.i128_checked += 1;
        if ok {
            tally.i128_pass += 1;
        }
    }
    if b == 0 {
        return;
    }
    let (q, r) = match (int_div(a, b), int_mod(a, b)) {
        (SpecResult::Open { .. }, _) | (_, SpecResult::Open { .. }) => {
            tally.open += 1;
            return;
        }
        (SpecResult::Value(Value::Int(q)), SpecResult::Value(Value::Int(r))) => (q, r),
        _ => {
            tally.open += 1;
            return;
        }
    };
    tally.checked += 1;
    let prod = match int_mul(q, b) {
        SpecResult::Value(Value::Int(v)) => v,
        SpecResult::Panic { .. } => {
            tally.panic_reconstruct += 1;
            return;
        }
        _ => unreachable!("mul returns value or panic"),
    };
    match int_add(prod, r) {
        SpecResult::Value(Value::Int(sum)) => {
            if sum == a {
                tally.pass += 1;
            }
        }
        SpecResult::Panic { .. } => tally.panic_reconstruct += 1,
        _ => unreachable!("add returns value or panic"),
    }
}

#[derive(Clone, Debug, Default)]
pub struct RustDiff {
    pub cases: u64,
    pub agree: u64,
    /// Spec is open and Rust's checked op is None or Some. Counted, not a failure.
    pub spec_open: u64,
    pub disagree: u64,
}

fn tally_checked(spec: &SpecResult, rust: Option<i64>, diff: &mut RustDiff) {
    diff.cases += 1;
    match (spec, rust) {
        (SpecResult::Open { .. }, _) => diff.spec_open += 1,
        (SpecResult::Panic { .. }, None) => diff.agree += 1,
        (SpecResult::Value(Value::Int(v)), Some(r)) if *v == r => diff.agree += 1,
        _ => diff.disagree += 1,
    }
}

pub fn rust_diff_pair(a: i64, b: i64, diff: &mut RustDiff) {
    tally_checked(&int_add(a, b), a.checked_add(b), diff);
    tally_checked(&int_sub(a, b), a.checked_sub(b), diff);
    tally_checked(&int_mul(a, b), a.checked_mul(b), diff);
    tally_checked(&int_div(a, b), a.checked_div(b), diff);
    tally_checked(&int_mod(a, b), a.checked_rem(b), diff);
}

pub fn rust_diff_neg(a: i64, diff: &mut RustDiff) {
    tally_checked(&int_neg(a), a.checked_neg(), diff);
}

#[derive(Clone, Debug, Default)]
pub struct ProofCounts {
    pub demorgan_pairs: u64,
    pub demorgan_pass: u64,
    pub shortcircuit_skipped: u64,
    pub shortcircuit_evaluated: u64,
    pub identity: IdentityTally,
    pub rust: RustDiff,
    pub inprocess_fuzz_execs: u64,
    pub neg_mod_cases: u64,
    pub neg_mod_pass: u64,
    pub text_cases: u64,
    pub text_pass: u64,
    pub float_is_cases: u64,
    pub float_is_pass: u64,
}

pub fn run_proofs() -> ProofCounts {
    let mut c = ProofCounts::default();
    de_morgan(&mut c);
    short_circuit(&mut c);
    identity_space(&mut c);
    rust_space(&mut c);
    negative_mod(&mut c);
    text_cases(&mut c);
    float_is_cases(&mut c);
    c.inprocess_fuzz_execs = crate::fuzz::inprocess(50_000);
    c
}

fn de_morgan(c: &mut ProofCounts) {
    for a in [false, true] {
        for b in [false, true] {
            c.demorgan_pairs += 2;
            let not_and = bool_not(bool_and(a, || b));
            let or_not = bool_or(bool_not(a), || bool_not(b));
            if not_and == or_not {
                c.demorgan_pass += 1;
            }
            let not_or = bool_not(bool_or(a, || b));
            let and_not = bool_and(bool_not(a), || bool_not(b));
            if not_or == and_not {
                c.demorgan_pass += 1;
            }
        }
    }
}

fn short_circuit(c: &mut ProofCounts) {
    let mut hit = false;
    let v = bool_and(false, || {
        hit = true;
        true
    });
    assert!(!v && !hit);
    c.shortcircuit_skipped += 1;

    hit = false;
    let v = bool_or(true, || {
        hit = true;
        false
    });
    assert!(v && !hit);
    c.shortcircuit_skipped += 1;

    hit = false;
    let v = bool_and(true, || {
        hit = true;
        false
    });
    assert!(!v && hit);
    c.shortcircuit_evaluated += 1;

    hit = false;
    let v = bool_or(false, || {
        hit = true;
        true
    });
    assert!(v && hit);
    c.shortcircuit_evaluated += 1;
}

fn interesting_ints() -> Vec<i64> {
    let mut v = vec![
        i64::MIN,
        i64::MIN + 1,
        i64::MIN / 2,
        -1_000_003,
        -1000,
        -3,
        -2,
        -1,
        0,
        1,
        2,
        3,
        1000,
        1_000_003,
        i64::MAX / 2,
        i64::MAX - 1,
        i64::MAX,
    ];
    let mut state = 0xdecafbad_u64;
    for _ in 0..400 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        v.push(state as i64);
    }
    v.sort_unstable();
    v.dedup();
    v
}

fn identity_space(c: &mut ProofCounts) {
    let xs = interesting_ints();
    for &a in &xs {
        for &b in &xs {
            identity_one(a, b, &mut c.identity);
        }
    }
}

fn rust_space(c: &mut ProofCounts) {
    let xs = interesting_ints();
    for &a in &xs {
        rust_diff_neg(a, &mut c.rust);
        for &b in &xs {
            rust_diff_pair(a, b, &mut c.rust);
        }
    }
}

fn negative_mod(c: &mut ProofCounts) {
    // Hand values from "truncates toward zero" and "sign of the dividend".
    let cases = [
        (5, 2, 2, 1),
        (5, -2, -2, 1),
        (-5, 2, -2, -1),
        (-5, -2, 2, -1),
        (7, -3, -2, 1),
        (-7, 3, -2, -1),
        (-7, -3, 2, -1),
        (i64::MIN, 2, i64::MIN / 2, 0),
        (i64::MIN, -2, i64::MIN / -2, 0),
    ];
    for (a, b, q, r) in cases {
        c.neg_mod_cases += 1;
        let ok = int_div(a, b) == SpecResult::Value(Value::Int(q))
            && int_mod(a, b) == SpecResult::Value(Value::Int(r));
        if ok {
            c.neg_mod_pass += 1;
        }
    }
}

fn text_cases(c: &mut ProofCounts) {
    let pairs = [
        ("a", "b", Ordering::Less),
        ("b", "a", Ordering::Greater),
        ("ab", "ab", Ordering::Equal),
        ("ab", "abc", Ordering::Less),
        ("abc", "ab", Ordering::Greater),
        ("e", "é", Ordering::Less),
        ("z", "é", Ordering::Less),
        ("\u{FFFD}", "\u{1F600}", Ordering::Less),
    ];
    for (a, b, ord) in pairs {
        c.text_cases += 1;
        if text_cmp(a, b) == ord {
            c.text_pass += 1;
        }
    }
    c.text_cases += 1;
    if text_add("ja", "ne") == "jane" {
        c.text_pass += 1;
    }
}

fn float_is_cases(c: &mut ProofCounts) {
    let nan = f64::NAN.to_bits();
    let neg_nan = (-f64::NAN).to_bits();
    let zero = 0f64.to_bits();
    let neg_zero = (-0.0f64).to_bits();
    let one = 1.0f64.to_bits();
    let checks = [
        !float_is(nan, nan),
        !float_is(nan, neg_nan),
        !float_is(nan, zero),
        float_is(zero, neg_zero),
        float_is(one, 1.0f64.to_bits()),
        !float_is(one, zero),
    ];
    for ok in checks {
        c.float_is_cases += 1;
        if ok {
            c.float_is_pass += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proofs_hold() {
        let c = run_proofs();
        assert_eq!(c.demorgan_pass, c.demorgan_pairs);
        assert_eq!(c.demorgan_pairs, 8);
        assert!(c.shortcircuit_skipped >= 2);
        assert!(c.shortcircuit_evaluated >= 2);
        assert_eq!(c.identity.pass, c.identity.checked);
        assert!(c.identity.checked > 1000);
        assert_eq!(c.identity.i128_pass, c.identity.i128_checked);
        assert_eq!(c.rust.disagree, 0);
        assert!(c.rust.spec_open > 0, "the open Int corners must show up against checked_*");
        assert_eq!(c.neg_mod_pass, c.neg_mod_cases);
        assert_eq!(c.text_pass, c.text_cases);
        assert_eq!(c.float_is_pass, c.float_is_cases);
        assert_eq!(c.inprocess_fuzz_execs, 50_000);
        assert_eq!(int_div(1, 0), SpecResult::Panic { code: "JB5003" });
        assert_eq!(int_div(i64::MIN, -1), SpecResult::Open { gap: "int-div-min" });
        assert_eq!(int_mod(1, 0), SpecResult::Open { gap: "int-mod-zero" });
        assert_eq!(int_mod(i64::MIN, -1), SpecResult::Open { gap: "int-mod-min" });
        assert_eq!(int_neg(i64::MIN), SpecResult::Panic { code: "JB5001" });
        assert_eq!(int_add(i64::MAX, 1), SpecResult::Panic { code: "JB5001" });
    }
}
