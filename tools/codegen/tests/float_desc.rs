//! Float `.description` against the Rust oracle in `show_f`.

use std::io::Write;
use std::process::{Command, Stdio};

fn show_f(v: f64) -> String {
    if v.is_nan() {
        return "nan".into();
    }
    if v.is_infinite() {
        return if v.is_sign_negative() {
            "-inf".into()
        } else {
            "inf".into()
        };
    }
    if v == 0.0 {
        return if v.is_sign_negative() {
            "-0.0".into()
        } else {
            "0.0".into()
        };
    }
    let text = format!("{v}");
    if text.contains('.') || text.contains('e') || text.contains('E') {
        text
    } else {
        format!("{text}.0")
    }
}

#[test]
fn c_formatter_matches_rust_display() {
    let bin = std::env::temp_dir().join(format!("jbshow-{}", std::process::id()));
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("rt/showf.c");
    let compile = Command::new("clang")
        .args(["-O2", "-DJB_SHOW_MAIN", "-o"])
        .arg(&bin)
        .arg(&src)
        .output()
        .expect("clang");
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let mut child = Command::new(&bin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = String::new();
    let mut expect = Vec::new();
    let mut push = |bits: u64| {
        input.push_str(&format!("f {bits:016x}\n"));
        expect.push(show_f(f64::from_bits(bits)));
    };
    for bits in [
        0u64,
        0x8000_0000_0000_0000,
        0x7ff0_0000_0000_0000,
        0xfff0_0000_0000_0000,
        0x7ff8_0000_0000_0000,
        0xfff8_0000_0000_0001,
        0x3ff0_0000_0000_0000,
        0x3ff0_0000_0000_0001,
        1,
        0x4311_62a4_f20a_b305,
        0x75e0_0000_0000_0000,
    ] {
        push(bits);
    }
    for v in [0.1, 0.3, 1.5, 10.0, -0.1, 1e20, 1e-7, 2.5, f64::MIN, f64::MAX] {
        push(v.to_bits());
    }
    let mut state = 7u64;
    for _ in 0..80 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        push(state);
    }
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let lines: Vec<String> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(lines.len(), expect.len());
    for (i, (got, want)) in lines.iter().zip(expect.iter()).enumerate() {
        assert_eq!(got, want, "sample {i}");
    }
    let _ = std::fs::remove_file(&bin);
}
