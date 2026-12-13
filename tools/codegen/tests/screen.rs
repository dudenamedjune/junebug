use jb_codegen::{build_source, BuildOpts, Target};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn build(file: &std::path::Path) -> PathBuf {
    let out = std::env::temp_dir().join(format!(
        "jb-screen-{}-{}.wasm",
        std::process::id(),
        file.file_stem().unwrap().to_string_lossy()
    ));
    build_source(
        file,
        &BuildOpts {
            target: Target::Wasm32Unknown,
            opt: 0,
            debug: false,
            emit_ll: None,
            link_unused_crypto: false,
        },
        &out,
    )
    .unwrap_or_else(|e| panic!("build {}: {e}", file.display()));
    out
}

fn exports(path: &std::path::Path) -> String {
    let dump = Command::new("wasm-objdump")
        .args(["-x"])
        .arg(path)
        .output()
        .expect("wasm-objdump");
    assert!(
        dump.status.success(),
        "{}",
        String::from_utf8_lossy(&dump.stderr)
    );
    String::from_utf8(dump.stdout).unwrap()
}

#[test]
fn screen_exports_event_buffer_and_hello_does_not() {
    let screen = build(&repo().join("hosts/web/counter.jb"));
    let text = exports(&screen);
    for name in [
        "jb_entry",
        "jb_event",
        "jb_event_buf_ptr",
        "jb_event_buf_cap",
        "jb_state",
    ] {
        assert!(text.contains(name), "{name} missing\n{text}");
    }
    assert!(!text.contains("jb_paint"), "{text}");
    assert!(!text.contains("wasi"), "{text}");
    let hello = build(&repo().join("examples/01-hello/main.jb"));
    let hello_text = exports(&hello);
    for name in [
        "jb_event",
        "jb_event_buf_ptr",
        "jb_event_buf_cap",
        "jb_state",
        "jb_paint",
    ] {
        assert!(
            !hello_text.contains(name),
            "hello exports {name}\n{hello_text}"
        );
    }
    let _ = fs::remove_file(screen);
    let _ = fs::remove_file(hello);
}

#[test]
fn shapes_emit_a_typed_record() {
    let wasm = build(&repo().join("hosts/web/shapes.jb"));
    let host = repo().join("hosts/web/host.mjs");
    let script = std::env::temp_dir().join(format!("jb-shapes-{}.mjs", std::process::id()));
    fs::write(
        &script,
        format!(
            "import {{ readFileSync }} from 'node:fs';\n\
             import {{ mount }} from '{}';\n\
             const session = mount(readFileSync('{}'));\n\
             if (session.status !== 0) {{\n\
               console.error(session.stderr);\n\
               process.exit(2);\n\
             }}\n\
             const snap = session.states[0];\n\
             if (snap[0] !== 1) process.exit(3);\n\
             const json = new TextDecoder().decode(snap.subarray(1));\n\
             const value = JSON.parse(json);\n\
             if (value.n !== 2 || value.ok !== true || value.line !== 'hi' || value.mood.reading.title !== 'x') {{\n\
               console.error(json);\n\
               process.exit(1);\n\
             }}\n\
             console.log(json);\n",
            host.display(),
            wasm.display()
        ),
    )
    .unwrap();
    let out = Command::new("node").arg(&script).output().expect("node");
    assert!(
        out.status.success(),
        "stdout {}\nstderr {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\"reading\":{\"title\":\"x\"}"), "{text}");
    let _ = fs::remove_file(&script);
    let _ = fs::remove_file(wasm);
}

/// Digits, one point, and digits. Rust's `f64` parser accepts it, and the
/// checker rewrites it through `Debug` before codegen.
fn fixed_float_lexeme(v: f64) -> String {
    let rendered = format!("{v:.1100}");
    assert!(
        !rendered.contains('e') && !rendered.contains('E'),
        "fixed rendering used an exponent: {rendered}"
    );
    let mut text = rendered.trim_end_matches('0').to_string();
    if text.ends_with('.') {
        text.push('0');
    }
    if !text.contains('.') {
        text.push_str(".0");
    }
    let back: f64 = text.parse().expect("lexeme parses");
    assert_eq!(back.to_bits(), v.to_bits(), "{text}");
    text
}

fn json_number<'a>(json: &'a str, key: &str) -> &'a str {
    let pat = format!("\"{key}\":");
    let at = json
        .find(&pat)
        .unwrap_or_else(|| panic!("missing {key} in {json}"))
        + pat.len();
    let rest = &json[at..];
    let end = rest
        .find(|c: char| c == ',' || c == '}')
        .unwrap_or_else(|| panic!("unterminated {key} in {json}"));
    &rest[..end]
}

#[test]
fn extreme_floats_round_trip_through_jb_state() {
    // 1e300 and 5e-324 are hundreds of digits with no exponent. 1e61 is the
    // 62-digit case: the formatter writes 62 digits, then ".0" (64 bytes).
    // A 64-byte buffer keeps 63 characters and leaves a trailing '.'.
    let huge = fixed_float_lexeme(1e300);
    let tiny = fixed_float_lexeme(5e-324);
    let digits62 = fixed_float_lexeme(1e61);
    let src = format!(
        "type State has\n  huge: Float\n  tiny: Float\n  digits62: Float\n\ntype Action is one of\n  stay\n\nto init gives State\n  State(huge: {huge}, tiny: {tiny}, digits62: {digits62})\n\nto update(state: State, action: Action) gives State\n  match action\n    stay => state\n"
    );
    let file = std::env::temp_dir().join(format!("jb-float-state-{}.jb", std::process::id()));
    fs::write(&file, &src).unwrap();
    let wasm = build(&file);
    let host = repo().join("hosts/web/host.mjs");
    let script = std::env::temp_dir().join(format!("jb-float-state-{}.mjs", std::process::id()));
    fs::write(
        &script,
        format!(
            "import {{ readFileSync }} from 'node:fs';\n\
             import {{ mount }} from '{}';\n\
             const session = mount(readFileSync('{}'));\n\
             if (session.status !== 0) {{\n\
               console.error(session.stderr);\n\
               process.exit(2);\n\
             }}\n\
             const snap = session.states[0];\n\
             if (!snap || snap[0] !== 1) process.exit(3);\n\
             const json = new TextDecoder().decode(snap.subarray(1));\n\
             const value = JSON.parse(json);\n\
             const want = {{ huge: 1e300, tiny: 5e-324, digits62: 1e61 }};\n\
             for (const key of Object.keys(want)) {{\n\
               if (value[key] !== want[key]) {{\n\
                 console.error(key, value[key], want[key]);\n\
                 console.error(json);\n\
                 process.exit(1);\n\
               }}\n\
             }}\n\
             console.log(json);\n",
            host.display(),
            wasm.display()
        ),
    )
    .unwrap();
    let out = Command::new("node").arg(&script).output().expect("node");
    assert!(
        out.status.success(),
        "stdout {}\nstderr {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    let json = text.trim();
    let parsed: serde_json::Value = serde_json::from_str(json).unwrap_or_else(|e| {
        panic!("serde_json: {e}\n{json}");
    });
    // 1e300 and 5e-324 must come back as the same bits. A 64-byte buffer
    // would emit a short prefix that still parses, as 1e62 or as 0.
    let expect = [("huge", 1e300_f64), ("tiny", 5e-324)];
    for (key, want) in expect {
        let token = json_number(json, key);
        assert!(
            token.len() > 63,
            "{key} serialized in {} bytes, which fits the old 64-byte buffer: {token}",
            token.len()
        );
        assert!(
            !token.ends_with('.'),
            "{key} ends with a bare point: {token}"
        );
        let got = parsed[key]
            .as_f64()
            .unwrap_or_else(|| panic!("{key} is not an f64: {token}"));
        assert_eq!(
            got.to_bits(),
            want.to_bits(),
            "{key} token {token} parsed as {got:e}"
        );
        println!("{key} len={} json={token}", token.len());
    }
    // 62 digits then ".0". The old buffer kept 63 characters and a trailing '.'.
    let token = json_number(json, "digits62");
    assert!(
        token.len() > 63 && token.ends_with(".0"),
        "digits62 token {token}"
    );
    assert!(
        parsed["digits62"].as_f64().is_some_and(f64::is_finite),
        "digits62 token {token}"
    );
    println!("digits62 len={} json={token}", token.len());
    let _ = fs::remove_file(&script);
    let _ = fs::remove_file(&file);
    let _ = fs::remove_file(wasm);
}

#[test]
fn prose_state_replays_events() {
    let wasm = build(&repo().join("tools/ir/tests/fixtures/prose-state.jb"));
    let text = exports(&wasm);
    for name in [
        "jb_entry",
        "jb_event",
        "jb_event_buf_ptr",
        "jb_event_buf_cap",
        "jb_state",
    ] {
        assert!(text.contains(name), "{name} missing\n{text}");
    }
    let host = repo().join("hosts/web/host.mjs");
    let script = std::env::temp_dir().join(format!("jb-prose-state-{}.mjs", std::process::id()));
    fs::write(
        &script,
        format!(
            "import {{ readFileSync }} from 'node:fs';\n\
             import {{ mount }} from '{}';\n\
             const session = mount(readFileSync('{}'));\n\
             if (session.status !== 0) {{\n\
               console.error(session.stderr);\n\
               process.exit(2);\n\
             }}\n\
             function jsonAt(i) {{\n\
               const snap = session.states[i];\n\
               if (!snap || snap[0] !== 1) {{\n\
                 console.error('missing state', i, session.states.length);\n\
                 process.exit(3);\n\
               }}\n\
               return new TextDecoder().decode(snap.subarray(1));\n\
             }}\n\
             const start = JSON.parse(jsonAt(0));\n\
             if (start.count !== 0) {{\n\
               console.error(jsonAt(0));\n\
               process.exit(1);\n\
             }}\n\
             session.sendEvent('addOne');\n\
             const added = JSON.parse(jsonAt(1));\n\
             if (added.count !== 1) {{\n\
               console.error(jsonAt(1));\n\
               process.exit(1);\n\
             }}\n\
             session.sendEvent('stay');\n\
             const stayed = JSON.parse(jsonAt(2));\n\
             if (stayed.count !== 1) {{\n\
               console.error(jsonAt(2));\n\
               process.exit(1);\n\
             }}\n\
             console.log(jsonAt(0));\n\
             console.log(jsonAt(1));\n\
             console.log(jsonAt(2));\n",
            host.display(),
            wasm.display()
        ),
    )
    .unwrap();
    let out = Command::new("node").arg(&script).output().expect("node");
    assert!(
        out.status.success(),
        "stdout {}\nstderr {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let printed = String::from_utf8(out.stdout).unwrap();
    assert!(printed.contains("{\"count\":0}"), "{printed}");
    assert!(printed.contains("{\"count\":1}"), "{printed}");
    let _ = fs::remove_file(&script);
    let _ = fs::remove_file(wasm);
}
