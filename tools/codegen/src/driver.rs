//! Invoke clang on the emitted LLVM IR and the C runtime.

use crate::emit::{emit_llvm, Target};
use jb_ir::compile;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Debug)]
pub struct BuildOpts {
    pub target: Target,
    pub opt: u8,
    pub debug: bool,
    /// Also copy the `.ll` text to this path.
    pub emit_ll: Option<PathBuf>,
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
    let ll = emit_llvm(&compiled.module, opts.target).map_err(|e| e.to_string())?;
    if let Some(path) = &opts.emit_ll {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        fs::write(path, &ll).map_err(|e| format!("write {}: {e}", path.display()))?;
    }
    compile_ll(&ll, opts, out)?;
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
    let mut cmd = Command::new(&clang);
    cmd.arg(format!("--target={}", opts.target.clang_target()))
        .arg(format!("-O{}", opts.opt))
        .arg("-fno-fast-math")
        .arg("-o")
        .arg(out)
        .arg(&ll_path)
        .arg(rt_dir.join("entry.c"))
        .arg(rt_dir.join("rt.c"));
    if opts.debug {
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

fn clang_for(target: Target) -> Result<PathBuf, String> {
    match target {
        Target::X86_64PcLinuxGnu => host_clang(),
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
