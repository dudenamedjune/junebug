//! `jb` command coverage: check, fmt, build, host contracts, and pkg.

use serde_json::Value;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn jb(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_jb"))
        .args(args)
        .output()
        .unwrap_or_else(|err| panic!("spawn jb: {err}"))
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("jb-cli-{}-{}", std::process::id(), name));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_jb(dir: &Path, name: &str, src: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, src).unwrap();
    path
}

#[test]
fn version_help_and_usage_codes() {
    let version = jb(&["--version"]);
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(version.stdout).unwrap(),
        format!("jb {}\n", env!("CARGO_PKG_VERSION"))
    );

    let help = jb(&["--help"]);
    assert_eq!(help.status.code(), Some(0));
    let text = String::from_utf8(help.stdout).unwrap();
    assert!(text.contains("jb check <path> [--json]"), "{text}");
    assert!(text.contains("--emit-host ts|c|py|swift|kt"), "{text}");
    assert!(text.contains("--emit-bindings ts"), "{text}");
    assert!(text.contains("--bindings-out <path>"), "{text}");
    assert!(text.contains("jb lsp"), "{text}");
    let bad_bindings = jb(&[
        "build",
        "x.jb",
        "--target",
        "native",
        "--emit-bindings",
        "js",
    ]);
    assert_eq!(bad_bindings.status.code(), Some(2));
    let orphan_bindings = jb(&[
        "build",
        "x.jb",
        "--target",
        "native",
        "--bindings-out",
        "/tmp/out.bindings.ts",
    ]);
    assert_eq!(orphan_bindings.status.code(), Some(2));

    let bare = jb(&[]);
    assert_eq!(bare.status.code(), Some(2));
    let unknown = jb(&["nope"]);
    assert_eq!(unknown.status.code(), Some(2));
    let missing = jb(&["check"]);
    assert_eq!(missing.status.code(), Some(2));
}

#[test]
fn check_json_hello_suggestion_and_secret() {
    let hello = repo().join("examples/01-hello");
    let ok = jb(&["check", "--json", hello.to_str().unwrap()]);
    assert_eq!(
        ok.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let report: Value = serde_json::from_slice(&ok.stdout).unwrap();
    assert_eq!(report["ok"], true);
    assert_eq!(report["diagnostics"], serde_json::json!([]));
    assert!(report["file"]
        .as_str()
        .unwrap()
        .ends_with("examples/01-hello/main.jb"));

    let dir = scratch("check");
    let bad = write_jb(&dir, "set.jb", "Set count to 0.\n");
    let bad_out = jb(&["check", bad.to_str().unwrap(), "--json"]);
    assert_eq!(bad_out.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&bad_out.stdout).unwrap();
    assert_eq!(report["ok"], false);
    let suggestion = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|diag| diag["suggestion"] == "Start with count at 0.")
        .unwrap();
    assert_eq!(suggestion["line"], 1);
    assert!(suggestion["message"]
        .as_str()
        .unwrap()
        .contains("unknown sentence"));
    assert!(suggestion["code"].as_str().unwrap().starts_with("JB"));

    let leak = write_jb(
        &dir,
        "secret.jb",
        "Remember the password as \"hunter2-secret-value\".\nSay the password.\nRemember the n as 9223372036854775808.\n",
    );
    let leak_out = jb(&["check", "--json", leak.to_str().unwrap()]);
    assert_eq!(leak_out.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&leak_out.stdout).unwrap();
    assert_eq!(report["ok"], false);
    let codes: Vec<&str> = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|diag| diag["code"].as_str().unwrap())
        .collect();
    assert!(codes.contains(&"JB2021"), "{codes:?}");
    assert!(codes.contains(&"JB4101"), "{codes:?}");
    assert!(codes.contains(&"JB0004"), "{codes:?}");
    for diag in report["diagnostics"].as_array().unwrap() {
        assert!(diag["line"].as_u64().unwrap() >= 1);
        assert!(diag["column"].as_u64().unwrap() >= 1);
        assert!(diag.get("suggestion").is_some());
        assert!(diag.get("message").is_some());
        assert!(diag.get("end_line").is_some());
        assert!(diag.get("end_column").is_some());
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn fmt_check_examples_01_through_06() {
    for name in [
        "01-hello",
        "02-config",
        "03-shapes",
        "04-eval",
        "05-counter",
        "06-words",
    ] {
        let path = repo().join("examples").join(name);
        let before = fs::read(path.join("main.jb")).unwrap();
        let out = jb(&["fmt", "--check", path.to_str().unwrap()]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{name}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(fs::read(path.join("main.jb")).unwrap(), before);
    }

    let dir = scratch("fmt");
    let messy = write_jb(&dir, "messy.jb", "Start  with   count at 0.\n");
    let out = jb(&["fmt", messy.to_str().unwrap(), "--check"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("is not formatted"));
    assert_eq!(
        fs::read_to_string(&messy).unwrap(),
        "Start  with   count at 0.\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn build_targets_and_host_contracts() {
    let hello = repo().join("examples/01-hello/main.jb");
    let hello = hello.to_str().unwrap();
    let cases = [
        ("native", "hello-native", "py", "junebug_host.py"),
        ("wasi", "hello.wasm", "c", "junebug-host.h"),
        ("browser", "hello-browser.wasm", "ts", "junebug-host.d.ts"),
        ("native", "hello-swift", "swift", "JunebugHost.swift"),
        ("native", "hello-kt", "kt", "JunebugHost.kt"),
    ];
    for (target, bin_name, lang, host_name) in cases {
        let dir = scratch(&format!("build-{lang}"));
        let bin = dir.join(bin_name);
        let host = dir.join(host_name);
        let out = jb(&[
            "build",
            hello,
            "--target",
            target,
            "-o",
            bin.to_str().unwrap(),
            "--emit-host",
            lang,
            "--host-out",
            host.to_str().unwrap(),
        ]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{target} {lang}\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(bin.is_file(), "{target} produced no binary");
        let text = fs::read_to_string(&host).unwrap();
        assert!(text.contains("JB_HOST_ABI_MAJOR"), "{host_name}");
        assert!(text.contains("JB_HOST_ABI_MINOR"), "{host_name}");
        assert!(text.contains("jb_host_abi_check"), "{host_name}");
        assert!(text.contains("jb_print"), "{host_name}");
        if lang == "py" {
            let compiled = Command::new("python3")
                .args(["-m", "py_compile"])
                .arg(&host)
                .status()
                .expect("python3");
            assert!(
                compiled.success(),
                "py_compile failed for {}",
                host.display()
            );
            let imported = Command::new("python3")
                .arg("-c")
                .arg("import junebug_host; junebug_host.jb_host_abi_check(2, 0)")
                .current_dir(&dir)
                .status()
                .expect("python3");
            assert!(imported.success(), "importing {} failed", host.display());
        }
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn pkg_smoke() {
    ensure_sibling("jb-pkg", "jb-pkg");
    let out = jb(&["pkg", "--help"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("jb-pkg init"), "{text}");
    assert!(text.contains("keygen"), "{text}");
}

#[test]
fn lsp_initialize() {
    ensure_sibling("jb-lsp", "jb-lsp");
    let mut child = Command::new(env!("CARGO_BIN_EXE_jb"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("jb lsp");
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "processId": null, "rootUri": null, "capabilities": {} }
    });
    let bytes = serde_json::to_vec(&body).unwrap();
    write!(stdin, "Content-Length: {}\r\n\r\n", bytes.len()).unwrap();
    stdin.write_all(&bytes).unwrap();
    stdin.flush().unwrap();
    drop(stdin);

    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut stdout = stdout;
        let mut header = Vec::new();
        let mut buf = [0u8; 1];
        loop {
            let n = stdout.read(&mut buf).unwrap_or(0);
            if n == 0 {
                let _ = tx.send(Err("jb lsp closed stdout".to_string()));
                return;
            }
            header.push(buf[0]);
            if header.ends_with(b"\r\n\r\n") {
                break;
            }
        }
        let header = String::from_utf8(header).unwrap_or_default();
        let Some(len) = header
            .lines()
            .find_map(|line| line.strip_prefix("Content-Length:"))
            .and_then(|rest| rest.trim().parse::<usize>().ok())
        else {
            let _ = tx.send(Err(format!("missing Content-Length in {header:?}")));
            return;
        };
        let mut message = vec![0u8; len];
        if stdout.read_exact(&mut message).is_err() {
            let _ = tx.send(Err("short lsp body".into()));
            return;
        }
        let _ = tx.send(Ok(message));
    });
    let message = match rx.recv_timeout(std::time::Duration::from_secs(5)) {
        Ok(message) => message.expect("jb lsp reply"),
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            panic!("jb lsp timed out");
        }
    };
    let value: Value = serde_json::from_slice(&message).unwrap();
    assert_eq!(value["id"], 1);
    assert_eq!(value["result"]["serverInfo"]["name"], "jb-lsp");
    let _ = child.kill();
    let _ = child.wait();
}

fn ensure_sibling(bin: &str, _package: &str) {
    let jb = PathBuf::from(env!("CARGO_BIN_EXE_jb"));
    let path = jb.parent().unwrap().join(bin);
    assert!(
        path.is_file(),
        "missing {} (build the workspace so {bin} sits next to jb)",
        path.display()
    );
}
