use jb_codegen::{build_source, host_target, run_program, BuildOpts, Target};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("jb-run-{}-{n}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

static SEQ: AtomicU64 = AtomicU64::new(0);

fn build(file: &Path, target: Target, opt: u8) -> PathBuf {
    let ext = match target {
        Target::Wasm32Wasip1 | Target::Wasm32Unknown => "wasm",
        Target::X86_64PcLinuxGnu => "bin",
    };
    let out = scratch(&format!("prog.{ext}"));
    build_source(
        file,
        &BuildOpts {
            target,
            opt,
            debug: true,
            emit_ll: None,
        },
        &out,
    )
    .unwrap_or_else(|e| panic!("build {} opt {opt}: {e}", file.display()));
    out
}

fn write_jb(name: &str, src: &str) -> PathBuf {
    let path = scratch(name);
    fs::write(&path, src).unwrap();
    path
}

fn assert_stdout(target: Target, opt: u8, file: &Path, expected: &[u8]) {
    let bin = build(file, target, opt);
    let run = run_program(&bin, target).unwrap();
    assert_eq!(
        run.status,
        0,
        "status {}\nstderr {}",
        run.status,
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        run.stdout,
        expected,
        "stdout {}",
        String::from_utf8_lossy(&run.stdout)
    );
}

fn assert_panic(target: Target, file: &Path, code: &str, message: &str) {
    let bin = build(file, target, 2);
    let run = run_program(&bin, target).unwrap();
    assert_eq!(
        run.status,
        70,
        "stderr {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(
        run.stdout.is_empty(),
        "stdout {}",
        String::from_utf8_lossy(&run.stdout)
    );
    let err = String::from_utf8(run.stderr).unwrap();
    let line = err.trim_end_matches('\n');
    assert_eq!(err.as_bytes().iter().filter(|b| **b == b'\n').count(), 1);
    assert!(line.starts_with('{') && line.ends_with('}'));
    assert!(line.contains(&format!("\"code\":\"{code}\"")));
    assert!(line.contains("\"severity\":\"panic\""));
    assert!(line.contains(&format!("\"message\":\"{message}\"")));
    assert!(!line.contains("\"rule\""));
    assert!(!line.contains("\"fix\""));
}

#[test]
fn native_hello_and_words() {
    let host = host_target().expect("host triple");
    assert_eq!(host, Target::X86_64PcLinuxGnu);
    for opt in [0u8, 2] {
        assert_stdout(
            host,
            opt,
            &repo().join("examples/01-hello/main.jb"),
            b"hello, world\n",
        );
        assert_stdout(
            host,
            opt,
            &repo().join("examples/06-words/main.jb"),
            b"5 distinct words\nthe x3, and x2\n",
        );
    }
}

#[test]
fn wasm_hello_and_words() {
    for opt in [0u8, 2] {
        assert_stdout(
            Target::Wasm32Wasip1,
            opt,
            &repo().join("examples/01-hello/main.jb"),
            b"hello, world\n",
        );
        assert_stdout(
            Target::Wasm32Wasip1,
            opt,
            &repo().join("examples/06-words/main.jb"),
            b"5 distinct words\nthe x3, and x2\n",
        );
    }
}

#[test]
fn native_checked_int_traps() {
    traps(Target::X86_64PcLinuxGnu);
}

#[test]
fn wasm_checked_int_traps() {
    traps(Target::Wasm32Wasip1);
}

#[test]
fn browser_checked_int_traps() {
    traps(Target::Wasm32Unknown);
}

fn traps(target: Target) {
    let overflow = write_jb(
        "overflow.jb",
        "to main\n  print(\"{9223372036854775807 + 1}\")\n",
    );
    assert_panic(target, &overflow, "JB5001", "integer overflow");
    let div = write_jb("div.jb", "to main\n  print(\"{1 / 0}\")\n");
    assert_panic(target, &div, "JB5003", "division by zero");
    let modulo = write_jb("mod.jb", "to main\n  print(\"{1 mod 0}\")\n");
    assert_panic(target, &modulo, "JB5003", "division by zero");
    let kept = write_jb(
        "kept.jb",
        "to main\n  print(\"ok\")\n  print(\"{1 / 0}\")\n",
    );
    let bin = build(&kept, target, 2);
    let run = run_program(&bin, target).unwrap();
    assert_eq!(run.status, 70);
    assert_eq!(run.stdout, b"ok\n");
    assert!(String::from_utf8_lossy(&run.stderr).contains("\"code\":\"JB5003\""));
}

#[test]
fn native_float_corners_and_min_int() {
    float_and_min(Target::X86_64PcLinuxGnu);
}

#[test]
fn wasm_float_corners_and_min_int() {
    float_and_min(Target::Wasm32Wasip1);
}

#[test]
fn browser_float_corners_and_min_int() {
    float_and_min(Target::Wasm32Unknown);
}

#[test]
fn browser_hello_and_words() {
    for opt in [0u8, 2] {
        let hello = build(
            &repo().join("examples/01-hello/main.jb"),
            Target::Wasm32Unknown,
            opt,
        );
        assert_no_paint(&hello);
        assert_stdout(
            Target::Wasm32Unknown,
            opt,
            &repo().join("examples/01-hello/main.jb"),
            b"hello, world\n",
        );
        let words = build(
            &repo().join("examples/06-words/main.jb"),
            Target::Wasm32Unknown,
            opt,
        );
        assert_no_paint(&words);
        assert_stdout(
            Target::Wasm32Unknown,
            opt,
            &repo().join("examples/06-words/main.jb"),
            b"5 distinct words\nthe x3, and x2\n",
        );
    }
}

#[test]
fn enum_match_on_every_target() {
    let file = repo().join("tools/ir/tests/fixtures/enums.jb");
    for target in [Target::X86_64PcLinuxGnu, Target::Wasm32Wasip1, Target::Wasm32Unknown] {
        assert_stdout(target, 2, &file, b"2\n");
    }
}

#[test]
fn main_failure_exits_1() {
    let file = write_jb(
        "fail.jb",
        "to main gives Nothing or Text\n  fail \"nope\"\n",
    );
    for target in [Target::X86_64PcLinuxGnu, Target::Wasm32Wasip1, Target::Wasm32Unknown] {
        let bin = build(&file, target, 2);
        let run = run_program(&bin, target).unwrap();
        assert_eq!(run.status, 1, "{}", String::from_utf8_lossy(&run.stderr));
        assert_eq!(run.stderr, b"nope");
        assert!(run.stdout.is_empty());
    }
}

#[test]
fn div_panic_column_is_the_operator() {
    let file = write_jb("col.jb", "to main\n  print(\"{1 / 0}\")\n");
    for target in [Target::X86_64PcLinuxGnu, Target::Wasm32Wasip1, Target::Wasm32Unknown] {
        let bin = build(&file, target, 2);
        let run = run_program(&bin, target).unwrap();
        assert_eq!(run.status, 70, "{}", String::from_utf8_lossy(&run.stderr));
        let err = String::from_utf8(run.stderr).unwrap();
        assert!(err.contains("\"col\":13"), "{err}");
        assert!(err.contains("\"code\":\"JB5003\""));
        assert!(err.contains("\"message\":\"division by zero\""));
    }
}

#[test]
fn prelude_methods_run() {
    let src = r#"to main
  print("{"ab".count}")
  print("{"ab".isEmpty}")
  print("{Int.parse("12") or else 0}")
  print("{Float.parse("1.5") or else 0.0}")
  print("{3.min(1)}")
  print("{3.max(1)}")
  print("{"hello".startsWith("he")}")
  print("{"hello".endsWith("lo")}")
  print("{"hello".contains("ell")}")
  print("{"a-b-a".replace("-", "+")}")
  print("{"a,b".split(",")}")
  let xs be [10, 20]
  print("{xs.at(1) or else 0}")
  print("{xs.contains(10)}")
  print("{(-4).abs}")
  print("{(1.5).floor}")
  print("{(1.5).ceil}")
  print("{(1.5).rounded}")
  print("{2.asFloat}")
  print("{[1, 2].map(each => each * 2)}")
"#;
    let file = write_jb("prelude.jb", src);
    let expected = b"2\nfalse\n12\n1.5\n1\n3\ntrue\ntrue\ntrue\na+b+a\n[a, b]\n20\ntrue\n4\n1\n2\n2\n2.0\n[2, 4]\n";
    for target in [Target::X86_64PcLinuxGnu, Target::Wasm32Wasip1, Target::Wasm32Unknown] {
        assert_stdout(target, 2, &file, expected);
    }
}

fn assert_no_paint(wasm: &Path) {
    let dump = Command::new("wasm-objdump")
        .args(["-j", "Import", "-x"])
        .arg(wasm)
        .output()
        .expect("wasm-objdump");
    let text = String::from_utf8_lossy(&dump.stdout);
    assert!(dump.status.success(), "{text}{}", String::from_utf8_lossy(&dump.stderr));
    assert!(text.contains("jb_print"), "{text}");
    assert!(text.contains("jb_panic"), "{text}");
    assert!(!text.contains("jb_paint"), "{text}");
    assert!(!text.contains("wasi"), "{text}");
}

fn float_and_min(target: Target) {
    assert_stdout(
        target,
        2,
        &repo().join("tools/ir/tests/fixtures/float-ops.jb"),
        b"3.0\ninf\nnan\n-0.0\n-1.0\ntrue\n",
    );
    let min_div = write_jb(
        "mindiv.jb",
        "to main\n  let x be -9223372036854775807 - 1\n  print(\"{x / -1}\")\n",
    );
    assert_panic(target, &min_div, "JB5001", "integer overflow");
    let min_mod = write_jb(
        "minmod.jb",
        "to main\n  let x be -9223372036854775807 - 1\n  print(\"{x mod -1}\")\n",
    );
    assert_stdout(target, 2, &min_mod, b"0\n");
}
