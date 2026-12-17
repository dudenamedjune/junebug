//! Invoke clang on the emitted LLVM IR and the C runtime.

use crate::emit::{emit_llvm_with, EmitOpts, Target};
use jb_ir::compile;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

#[derive(Clone, Debug)]
pub struct BuildOpts {
    pub target: Target,
    pub opt: u8,
    pub debug: bool,
    /// Also copy the `.ll` text to this path.
    pub emit_ll: Option<PathBuf>,
    /// Pass the crypto archive on the link line even when the IR does not
    /// call it. The linker must leave the binary the same size.
    pub link_unused_crypto: bool,
}

#[derive(Clone, Debug)]
pub struct Artifact {
    pub triple: String,
    pub clang_target: String,
    pub opt: u8,
    pub debug: bool,
    pub path: PathBuf,
    pub bytes: u64,
}

#[derive(Clone, Debug)]
pub struct Run {
    pub status: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

pub fn host_target() -> Result<Target, String> {
    let clang = host_clang()?;
    let triple = dumpmachine(&clang)?;
    match triple.as_str() {
        "x86_64-pc-linux-gnu" => Ok(Target::X86_64PcLinuxGnu),
        other => Err(format!(
            "host triple {other} from {} has not been compiled and run by this backend",
            clang.display()
        )),
    }
}

pub fn build_source(file: &Path, opts: &BuildOpts, out: &Path) -> Result<Artifact, String> {
    if opts.opt != 0 && opts.opt != 2 {
        return Err(format!("opt level {} is not 0 or 2", opts.opt));
    }
    let src = fs::read_to_string(file).map_err(|e| format!("read {}: {e}", file.display()))?;
    let file_name = file.display().to_string();
    let compiled = compile(&src, &file_name).map_err(|e| e.to_string())?;
    let mut module = compiled.module;
    if opts.debug {
        crate::source_lines::apply(&mut module, &src);
    }
    let ll = emit_llvm_with(
        &module,
        EmitOpts {
            target: opts.target,
            debug: opts.debug,
            optimized: opts.opt != 0,
        },
    )
    .map_err(|e| e.to_string())?;
    if let Some(path) = &opts.emit_ll {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        fs::write(path, &ll).map_err(|e| format!("write {}: {e}", path.display()))?;
    }
    compile_ll(&ll, opts, out)?;
    if opts.debug && matches!(opts.target, Target::Wasm32Wasip1 | Target::Wasm32Unknown) {
        crate::wasm_map::attach(out, &module, &src)?;
    }
    let bytes = fs::metadata(out).map_err(|e| e.to_string())?.len();
    Ok(Artifact {
        triple: opts.target.triple().to_string(),
        clang_target: opts.target.clang_target().to_string(),
        opt: opts.opt,
        debug: opts.debug,
        path: out.to_path_buf(),
        bytes,
    })
}

pub fn run_program(path: &Path, target: Target) -> Result<Run, String> {
    let mut cmd = match target {
        Target::X86_64PcLinuxGnu => Command::new(path),
        Target::Wasm32Wasip1 => {
            let mut cmd = Command::new(wasmtime()?);
            cmd.arg(path);
            cmd
        }
        Target::Wasm32Unknown => {
            let mut cmd = Command::new(node()?);
            cmd.arg(browser_harness()?);
            cmd.arg(path);
            cmd
        }
    };
    let out = cmd
        .output()
        .map_err(|e| format!("run {}: {e}", path.display()))?;
    let status = out.status.code().unwrap_or(-1);
    Ok(Run {
        status,
        stdout: out.stdout,
        stderr: out.stderr,
    })
}

fn compile_ll(ll: &str, opts: &BuildOpts, out: &Path) -> Result<(), String> {
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let dir = std::env::temp_dir().join(format!(
        "jb-codegen-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let ll_path = dir.join("program.ll");
    fs::write(&ll_path, ll).map_err(|e| e.to_string())?;
    let clang = clang_for(opts.target)?;
    let rt_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("rt");
    let browser = opts.target == Target::Wasm32Unknown;
    let mut cmd = Command::new(&clang);
    cmd.arg(format!("--target={}", opts.target.clang_target()))
        .arg(format!("-O{}", opts.opt))
        .arg("-fno-fast-math")
        .arg("-o")
        .arg(out)
        .arg(&ll_path);
    if browser {
        cmd.arg("-DJB_FREESTANDING")
            .arg("-ffreestanding")
            .arg("-fno-builtin")
            .arg("-nostdlib")
            .arg("-ffunction-sections")
            .arg("-fdata-sections")
            .arg("-Wl,--gc-sections")
            .arg(format!("-fuse-ld={}", wasm_ld()?.display()))
            .arg("-Wl,--no-entry")
            .arg("-Wl,--export-memory")
            .arg("-Wl,--export=jb_entry")
            .arg("-Wl,--export=jb_fail_ptr")
            .arg("-Wl,--export=jb_fail_len")
            .arg("-Wl,--export=jb_halt_code_get")
            .arg("-Wl,-z,stack-size=65536");
        apply_store_event_flags(&mut cmd, ll, true);
    } else {
        cmd.arg(rt_dir.join("entry.c"));
        if opts.target == Target::Wasm32Wasip1 {
            cmd.arg(rt_dir.join("wasi_tls.c"));
        }
        apply_store_event_flags(&mut cmd, ll, false);
    }
    let crypto = references_crypto(ll);
    if crypto {
        cmd.arg("-DJB_LINK_CRYPTO");
        // ML-DSA-65 keygen and sign use more stack than the default wasm stack.
        cmd.arg("-Wl,-z,stack-size=8388608");
    }
    cmd.arg(rt_dir.join("rt.c"));
    if crypto || opts.link_unused_crypto {
        cmd.arg(crypto_archive(opts.target)?);
    }
    if opts.debug {
        // Keeps the DICompileUnit / DILocation metadata emitted for .jb lines.
        cmd.arg("-g");
    }
    if opts.target == Target::X86_64PcLinuxGnu {
        cmd.arg("-lm");
    }
    let output = cmd
        .output()
        .map_err(|e| format!("clang {}: {e}", clang.display()))?;
    if !output.status.success() {
        let _ = fs::remove_dir_all(&dir);
        return Err(format!(
            "clang failed ({})\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

fn apply_store_event_flags(cmd: &mut Command, ll: &str, browser: bool) {
    if ll.contains("@jb_rt_emit_state")
        || ll.contains("@jb_rt_emit_effects")
        || ll.contains("@jb_rt_contract")
    {
        cmd.arg("-DJB_LINK_STATE");
    }
    let event = ll.contains("@jb_rt_event") || ll.contains("@jb_store_dispatch");
    if event {
        cmd.arg("-DJB_LINK_EVENT");
        if browser {
            cmd.arg("-Wl,--export=jb_event");
            cmd.arg("-Wl,--export=jb_event_buf_ptr");
            cmd.arg("-Wl,--export=jb_event_buf_cap");
        }
    }
    if ll.contains("@jb_store_dispatch") {
        cmd.arg("-DJB_HAS_STORE");
        if browser && ll.contains("@jb_rt_contract") {
            cmd.arg("-Wl,--export=jb_restore");
        }
    }
}

fn clang_for(target: Target) -> Result<PathBuf, String> {
    match target {
        Target::X86_64PcLinuxGnu => host_clang(),
        Target::Wasm32Unknown => wasm_clang(),
        Target::Wasm32Wasip1 => {
            if let Ok(path) = std::env::var("JB_WASI_CLANG") {
                return Ok(PathBuf::from(path));
            }
            if let Some(path) = which("wasm32-wasip1-clang") {
                return Ok(path);
            }
            let bundled = PathBuf::from("/opt/wasi-sdk/bin/wasm32-wasip1-clang");
            if bundled.is_file() {
                return Ok(bundled);
            }
            Err("wasm32-wasip1 clang was not found (JB_WASI_CLANG, PATH, or /opt/wasi-sdk)".into())
        }
    }
}

fn host_clang() -> Result<PathBuf, String> {
    let mut candidates = Vec::new();
    if let Some(path) = which("clang") {
        candidates.push(path);
    }
    candidates.push(PathBuf::from("/usr/bin/clang"));
    let mut seen = Vec::new();
    for path in candidates {
        if seen.iter().any(|p: &PathBuf| p == &path) || !path.is_file() {
            continue;
        }
        seen.push(path.clone());
        if dumpmachine(&path).ok().as_deref() == Some("x86_64-pc-linux-gnu") {
            return Ok(path);
        }
    }
    Err("no clang whose -dumpmachine is x86_64-pc-linux-gnu".into())
}

fn wasm_clang() -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var("JB_WASM_CLANG") {
        let path = PathBuf::from(path);
        if !path.is_file() {
            return Err(format!("JB_WASM_CLANG is not a file: {}", path.display()));
        }
        return Ok(path);
    }
    let mut candidates = Vec::new();
    if let Some(path) = which("clang") {
        candidates.push(path);
    }
    candidates.push(PathBuf::from("/usr/bin/clang"));
    let mut seen = Vec::new();
    for path in candidates {
        if seen.iter().any(|p: &PathBuf| p == &path) || !path.is_file() {
            continue;
        }
        seen.push(path.clone());
        if has_wasm_target(&path) {
            return Ok(path);
        }
    }
    Err("no clang with the wasm32 target was found (set JB_WASM_CLANG)".into())
}

fn has_wasm_target(clang: &Path) -> bool {
    Command::new(clang)
        .arg("--print-targets")
        .output()
        .map(|out| {
            out.status.success() && String::from_utf8_lossy(&out.stdout).contains("wasm32")
        })
        .unwrap_or(false)
}

fn dumpmachine(clang: &Path) -> Result<String, String> {
    let out = Command::new(clang)
        .arg("-dumpmachine")
        .output()
        .map_err(|e| format!("{} -dumpmachine: {e}", clang.display()))?;
    if !out.status.success() {
        return Err(format!(
            "{} -dumpmachine failed: {}",
            clang.display(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn wasm_ld() -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var("JB_WASM_LD") {
        if Path::new(&path).is_file() {
            return Ok(PathBuf::from(path));
        }
    }
    for path in [
        "/opt/wasi-sdk/bin/wasm-ld",
        "/opt/homebrew/opt/lld/bin/wasm-ld",
        "/opt/homebrew/opt/llvm/bin/wasm-ld",
        "/usr/local/opt/lld/bin/wasm-ld",
        "/usr/lib/llvm-18/bin/wasm-ld",
        "/usr/bin/wasm-ld",
        "/usr/bin/wasm-ld-18",
    ] {
        if Path::new(path).is_file() {
            return Ok(PathBuf::from(path));
        }
    }
    which("wasm-ld")
        .ok_or_else(|| "wasm-ld was not found (JB_WASM_LD, /opt/wasi-sdk, llvm-18, or PATH)".into())
}

fn node() -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var("JB_NODE") {
        return Ok(PathBuf::from(path));
    }
    which("node").ok_or_else(|| "node is not on PATH".into())
}

fn browser_harness() -> Result<PathBuf, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("proof/browser.mjs");
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!("missing browser harness {}", path.display()))
    }
}

fn wasmtime() -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var("JB_WASMTIME") {
        return Ok(PathBuf::from(path));
    }
    which("wasmtime").ok_or_else(|| "wasmtime is not on PATH".into())
}

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

static SEQ: AtomicU64 = AtomicU64::new(0);
static CRYPTO_BUILD: Mutex<()> = Mutex::new(());

fn references_crypto(ll: &str) -> bool {
    ll.contains("@jb_rt_crypto_prove") || ll.contains("@jb_crypto_")
}

fn rustc_target(target: Target) -> &'static str {
    match target {
        Target::X86_64PcLinuxGnu => "x86_64-unknown-linux-gnu",
        Target::Wasm32Wasip1 => "wasm32-wasip1",
        Target::Wasm32Unknown => "wasm32-unknown-unknown",
    }
}

fn crypto_archive(target: Target) -> Result<PathBuf, String> {
    let _guard = CRYPTO_BUILD.lock().unwrap_or_else(|err| err.into_inner());
    let triple = rustc_target(target);
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../Cargo.toml");
    let target_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rt-crypto/target");
    let archive = target_dir
        .join(triple)
        .join("release")
        .join("libjb_rt_crypto.a");
    let mut cmd = Command::new("cargo");
    cmd.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(".."))
        .arg("rustc")
        .arg("--release")
        .arg("-p")
        .arg("jb-rt-crypto")
        .arg("--target")
        .arg(triple)
        .arg("--manifest-path")
        .arg(&manifest)
        .env("CARGO_TARGET_DIR", &target_dir)
        .env("RUSTFLAGS", "-C panic=abort")
        .arg("--")
        .arg("-C")
        .arg("panic=abort");
    let output = cmd
        .output()
        .map_err(|e| format!("cargo rustc jb-rt-crypto: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "jb-rt-crypto build failed ({})\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    if archive.is_file() {
        Ok(archive)
    } else {
        Err(format!("missing crypto archive {}", archive.display()))
    }
}

#[cfg(test)]
mod state_link {
    use super::*;

    #[test]
    fn browser_state_is_an_import_and_event_is_an_export() {
        let ll = r#"
target datalayout = "e-m:e-p:32:32-p10:8:8-p20:8:8-i64:64-n32:64-S128-ni:1:10:20"
target triple = "wasm32-unknown-unknown"
%jb.val = type { i32, i64 }
declare void @jb_rt_emit_state(ptr, i32)
declare void @jb_rt_shutdown()
define void @jb_store_dispatch(ptr %bytes, i32 %len) {
entry:
  ret void
}
define i32 @jb_entry() {
entry:
  %v = alloca %jb.val, align 8
  call void @jb_rt_emit_state(ptr %v, i32 0)
  call void @jb_rt_shutdown()
  ret i32 0
}
"#;
        let out = std::env::temp_dir().join(format!(
            "jb-state-{}-{}.wasm",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        compile_ll(
            ll,
            &BuildOpts {
                target: Target::Wasm32Unknown,
                opt: 0,
                debug: false,
                emit_ll: None,
                link_unused_crypto: false,
            },
            &out,
        )
        .unwrap();
        let dump = Command::new("wasm-objdump")
            .args(["-x"])
            .arg(&out)
            .output()
            .expect("wasm-objdump");
        let text = String::from_utf8_lossy(&dump.stdout);
        assert!(dump.status.success(), "{text}");
        assert!(text.contains("jb_state"), "{text}");
        assert!(!text.contains("jb_paint"), "{text}");
        assert!(text.contains("jb_print"), "{text}");
        assert!(text.contains("jb_panic"), "{text}");
        assert!(text.contains("jb_event"), "{text}");
        assert!(text.contains("jb_event_buf_ptr"), "{text}");
        assert!(text.contains("jb_event_buf_cap"), "{text}");
        assert!(!text.contains("wasi"), "{text}");
        let _ = fs::remove_file(&out);
    }
}
