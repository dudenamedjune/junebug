fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    println!("cargo:rustc-check-cfg=cfg(jb_no_valgrind)");
    println!("cargo:rerun-if-changed=vgclient.c");
    if target.contains("wasm32") {
        println!("cargo:rustc-cfg=jb_no_valgrind");
        return;
    }
    let out = std::env::var("OUT_DIR").unwrap();
    let obj = format!("{out}/vgclient.o");
    let status = std::process::Command::new("clang")
        .args(["-c", "-O2", "vgclient.c", "-o", &obj])
        .status()
        .expect("clang");
    assert!(status.success(), "clang vgclient.c");
    println!("cargo:rustc-link-arg={obj}");
}
