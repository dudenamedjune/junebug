use jb_codegen::{
    host_c_header, host_dts, host_kotlin, host_py, host_swift, HostLang, HOST_ABI_MAJOR,
    HOST_ABI_MINOR,
};
use std::path::Path;
use std::process::Command;

#[test]
fn committed_headers_match_the_boundary() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("proof");
    let files = [
        ("junebug-host.h", host_c_header()),
        ("junebug-host.d.ts", host_dts()),
        ("junebug_host.py", host_py()),
        ("JunebugHost.swift", host_swift()),
        ("JunebugHost.kt", host_kotlin()),
    ];
    if std::env::var_os("UPDATE_HOST").is_some() {
        for (name, body) in &files {
            std::fs::write(dir.join(name), body).unwrap();
        }
        return;
    }
    for (name, body) in files {
        let path = dir.join(name);
        let got = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(got, body, "{}", path.display());
    }
}

#[test]
fn every_contract_lists_the_same_functions_and_abi() {
    for lang in [
        HostLang::Ts,
        HostLang::C,
        HostLang::Py,
        HostLang::Swift,
        HostLang::Kt,
    ] {
        let text = lang.emit();
        for name in [
            "jb_print",
            "jb_panic",
            "jb_state",
            "jb_random",
            "jb_entry",
            "jb_fail_ptr",
            "jb_fail_len",
            "jb_halt_code_get",
            "jb_event",
            "jb_event_buf_ptr",
            "jb_event_buf_cap",
            "jb_host_abi_check",
            "JB_HOST_ABI_MAJOR",
            "JB_HOST_ABI_MINOR",
        ] {
            assert!(text.contains(name), "{:?} missing {name}", lang);
        }
        assert!(text.contains(&HOST_ABI_MAJOR.to_string()));
        assert!(text.contains(&HOST_ABI_MINOR.to_string()));
    }
    assert!(host_swift().contains("protocol JunebugHost"));
    assert!(host_kotlin().contains("interface JunebugHost"));
    let swift = host_swift();
    assert!(swift.contains("@_weakLinked"), "{swift}");
    assert!(swift.contains("@_silgen_name(\"_jb_event\")"), "{swift}");
    assert!(
        swift.contains("@_silgen_name(\"_jb_event_buf_ptr\")"),
        "{swift}"
    );
    assert!(
        swift.contains("@_silgen_name(\"_jb_event_buf_cap\")"),
        "{swift}"
    );
    assert!(swift.contains("if addr == 0 { return }"), "{swift}");
    assert!(
        !swift.contains("c_jb_event(ptr, Int32(raw.count))"),
        "send must not call jb_event unconditionally\n{swift}"
    );
    let kt = host_kotlin();
    assert!(
        kt.contains("val dest = if (len > 0) ByteArray(len) else ByteArray(0)"),
        "{kt}"
    );
    assert!(kt.contains("dest.copyInto(bytes, endIndex = n)"), "{kt}");
    assert!(
        !kt.contains("return bound().jb_random(copy(bytes, len))"),
        "jb_random must write the filled bytes back\n{kt}"
    );
    assert!(host_py().contains("class JunebugImports(Protocol)"));
    assert!(host_dts().contains("export function jb_host_abi_check"));
}

#[test]
fn c_header_compiles_and_rejects_a_newer_abi() {
    let dir = std::env::temp_dir().join(format!("jb-host-c-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("junebug-host.h"), host_c_header()).unwrap();
    std::fs::write(
        dir.join("check.c"),
        r#"
#include "junebug-host.h"
int main(void) {
    if (JB_HOST_ABI_MAJOR != 2 || JB_HOST_ABI_MINOR != 0) return 2;
    if (jb_host_abi_check(JB_HOST_ABI_MAJOR, JB_HOST_ABI_MINOR) != 0) return 3;
    if (jb_host_abi_check(1, 0) == 0) return 6;
    if (jb_host_abi_check(3, 0) == 0) return 4;
    if (jb_host_abi_check(2, 1) == 0) return 5;
    return 0;
}
"#,
    )
    .unwrap();
    let bin = dir.join("check");
    let compile = Command::new("clang")
        .args(["-Wall", "-Werror", "-o"])
        .arg(&bin)
        .arg(dir.join("check.c"))
        .status()
        .expect("clang");
    assert!(compile.success());
    let run = Command::new(&bin).status().expect("run");
    assert!(run.success());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn python_contract_imports_without_wasmtime() {
    let dir = std::env::temp_dir().join(format!("jb-host-py-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("junebug_host.py");
    std::fs::write(&path, host_py()).unwrap();
    let compiled = Command::new("python3")
        .args(["-m", "py_compile"])
        .arg(&path)
        .status()
        .expect("python3");
    assert!(compiled.success());
    let script = r#"
import junebug_host
junebug_host.jb_host_abi_check(2, 0)
try:
    junebug_host.jb_host_abi_check(1, 0)
except junebug_host.JunebugAbiError as err:
    text = str(err)
    assert "1.0" in text and "2.0" in text
else:
    raise SystemExit("old major was accepted")
try:
    junebug_host.jb_host_abi_check(2, 1)
except junebug_host.JunebugAbiError:
    pass
else:
    raise SystemExit("newer minor was accepted")
print("ok")
"#;
    let run = Command::new("python3")
        .arg("-c")
        .arg(script)
        .current_dir(&dir)
        .output()
        .expect("python3");
    assert!(
        run.status.success(),
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
}
