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
    assert!(dump.status.success(), "{}", String::from_utf8_lossy(&dump.stderr));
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
        "jb_paint",
    ] {
        assert!(text.contains(name), "{name} missing\n{text}");
    }
    assert!(!text.contains("wasi"), "{text}");
    let hello = build(&repo().join("examples/01-hello/main.jb"));
    let hello_text = exports(&hello);
    for name in ["jb_event", "jb_event_buf_ptr", "jb_event_buf_cap", "jb_paint"] {
        assert!(
            !hello_text.contains(name),
            "hello exports {name}\n{hello_text}"
        );
    }
    let _ = fs::remove_file(screen);
    let _ = fs::remove_file(hello);
}
