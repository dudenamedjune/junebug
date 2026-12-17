//! `jb` is the junebug command.
//!
//! `check` and `fmt` call `jb-fmt`, which runs the parser and the checker.
//! `build` calls `jb-codegen` and, when asked, writes one host contract from
//! the shared function table. `pkg` and `lsp` run the sibling workspace
//! binaries so this file does not reimplement them.

#![forbid(unsafe_code)]

use jb_codegen::{bindings_ts, build_source, host_target, BuildOpts, HostLang, Target};
use jb_fmt::{analyze, format_source, Diagnostic};
use serde::Serialize;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(code) => ExitCode::from(code as u8),
        Err(CliError::Usage(message)) => {
            eprintln!("jb: {message}");
            ExitCode::from(2)
        }
        Err(CliError::Failed(message)) => {
            eprintln!("jb: {message}");
            ExitCode::from(1)
        }
    }
}

fn run(args: Vec<String>) -> Result<u8, CliError> {
    if args.is_empty() {
        eprint!("{}", usage());
        return Ok(2);
    }
    match args[0].as_str() {
        "-h" | "--help" | "help" => {
            print!("{}", usage());
            Ok(0)
        }
        "-V" | "--version" => {
            println!("jb {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
        "check" => cmd_check(&args[1..]),
        "fmt" => cmd_fmt(&args[1..]),
        "build" => cmd_build(&args[1..]),
        "pkg" => delegate("jb-pkg", &args[1..]),
        "lsp" => {
            if args.len() != 1 {
                return Err(usage_err("jb lsp takes no arguments"));
            }
            delegate("jb-lsp", &[])
        }
        other if other.starts_with('-') => Err(usage_err(&format!("unknown flag {other}"))),
        other => Err(usage_err(&format!("unknown command {other}"))),
    }
}

fn cmd_check(args: &[String]) -> Result<u8, CliError> {
    let mut json = false;
    let mut path = None;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            "-h" | "--help" => {
                print!("{}", usage());
                return Ok(0);
            }
            other if other.starts_with('-') => {
                return Err(usage_err(&format!("unknown flag {other}")));
            }
            other => {
                if path.is_some() {
                    return Err(usage_err("jb check takes one path"));
                }
                path = Some(other);
            }
        }
    }
    let path = path.ok_or_else(|| usage_err("jb check needs a path"))?;
    let file = resolve_one(Path::new(path))?;
    let src =
        fs::read_to_string(&file).map_err(|err| failed(&format!("{}: {err}", file.display())))?;
    let report = analyze(&src);
    let diagnostics: Vec<DiagJson> = report.diagnostics.iter().map(diag_json).collect();
    let ok = diagnostics.is_empty();
    if json {
        let body = serde_json::to_string_pretty(&CheckJson {
            file: file.display().to_string(),
            ok,
            diagnostics,
        })
        .map_err(|err| failed(&err.to_string()))?;
        println!("{body}");
    } else {
        let mut err = io::stderr().lock();
        for diag in &report.diagnostics {
            let _ = writeln!(
                err,
                "{}:{}:{}: {} {}",
                file.display(),
                diag.line + 1,
                diag.start + 1,
                diag.code,
                diag.message
            );
            if let Some(suggestion) = &diag.fix_text {
                let _ = writeln!(err, "suggestion: {suggestion}");
            }
        }
    }
    Ok(if ok { 0 } else { 1 })
}

fn cmd_fmt(args: &[String]) -> Result<u8, CliError> {
    let mut check = false;
    let mut path = None;
    for arg in args {
        match arg.as_str() {
            "--check" => check = true,
            "-h" | "--help" => {
                print!("{}", usage());
                return Ok(0);
            }
            other if other.starts_with('-') => {
                return Err(usage_err(&format!("unknown flag {other}")));
            }
            other => {
                if path.is_some() {
                    return Err(usage_err("jb fmt takes one path"));
                }
                path = Some(other);
            }
        }
    }
    let path = path.ok_or_else(|| usage_err("jb fmt needs a path"))?;
    let files = collect_jb(Path::new(path))?;
    let mut dirty = false;
    for file in files {
        let src = fs::read_to_string(&file)
            .map_err(|err| failed(&format!("{}: {err}", file.display())))?;
        let formatted = match format_source(&src) {
            Ok(text) => text,
            Err(err) => {
                eprintln!(
                    "{}:{}: {} {}",
                    file.display(),
                    err.line,
                    err.code,
                    err.message
                );
                return Ok(1);
            }
        };
        if formatted == src {
            continue;
        }
        dirty = true;
        if check {
            eprintln!("{} is not formatted", file.display());
        } else if let Err(err) = fs::write(&file, formatted) {
            return Err(failed(&format!("{}: {err}", file.display())));
        }
    }
    Ok(if check && dirty { 1 } else { 0 })
}

fn cmd_build(args: &[String]) -> Result<u8, CliError> {
    let mut target = None;
    let mut out = None;
    let mut emit = None;
    let mut host_out = None;
    let mut emit_bindings = false;
    let mut bindings_out = None;
    let mut file = None;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        match arg.as_str() {
            "--target" => {
                target = Some(need(args, &mut index, "--target")?);
            }
            "-o" => {
                out = Some(PathBuf::from(need(args, &mut index, "-o")?));
            }
            "--emit-host" => {
                let name = need(args, &mut index, "--emit-host")?;
                let lang = HostLang::parse(&name)
                    .ok_or_else(|| usage_err("--emit-host is ts, c, py, swift, or kt"))?;
                if emit.is_some() {
                    return Err(usage_err("--emit-host was given twice"));
                }
                emit = Some(lang);
            }
            "--host-out" => {
                host_out = Some(PathBuf::from(need(args, &mut index, "--host-out")?));
            }
            "--emit-bindings" => {
                let name = need(args, &mut index, "--emit-bindings")?;
                if name != "ts" {
                    return Err(usage_err("--emit-bindings is ts"));
                }
                if emit_bindings {
                    return Err(usage_err("--emit-bindings was given twice"));
                }
                emit_bindings = true;
            }
            "--bindings-out" => {
                bindings_out = Some(PathBuf::from(need(args, &mut index, "--bindings-out")?));
            }
            "-h" | "--help" => {
                print!("{}", usage());
                return Ok(0);
            }
            other if other.starts_with('-') => {
                return Err(usage_err(&format!("unknown flag {other}")));
            }
            other => {
                if file.is_some() {
                    return Err(usage_err("jb build takes one path"));
                }
                file = Some(other.to_string());
            }
        }
        index += 1;
    }
    if host_out.is_some() && emit.is_none() {
        return Err(usage_err("--host-out needs --emit-host"));
    }
    if bindings_out.is_some() && !emit_bindings {
        return Err(usage_err("--bindings-out needs --emit-bindings"));
    }
    let file = file.ok_or_else(|| usage_err("jb build needs a path"))?;
    let target_name =
        target.ok_or_else(|| usage_err("jb build needs --target native, wasi, or browser"))?;
    let target = parse_target(&target_name)?;
    let source = resolve_one(Path::new(&file))?;
    let out = out.unwrap_or_else(|| default_out(&source, target));
    let artifact = build_source(
        &source,
        &BuildOpts {
            target,
            opt: 0,
            debug: false,
            emit_ll: None,
            link_unused_crypto: false,
        },
        &out,
    )
    .map_err(|err| failed(&err))?;
    eprintln!(
        "jb: {} -> {} ({} bytes)",
        artifact.triple,
        artifact.path.display(),
        artifact.bytes
    );
    if let Some(lang) = emit {
        let path = host_out.unwrap_or_else(|| beside(&out, lang.file_name()));
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| failed(&err.to_string()))?;
            }
        }
        fs::write(&path, lang.emit())
            .map_err(|err| failed(&format!("{}: {err}", path.display())))?;
        eprintln!("jb: host {} -> {}", lang.label(), path.display());
    }
    if emit_bindings {
        let src = fs::read_to_string(&source)
            .map_err(|err| failed(&format!("{}: {err}", source.display())))?;
        let body = bindings_ts(&src, &source.display().to_string()).map_err(|err| failed(&err))?;
        let path = bindings_out.unwrap_or_else(|| out.with_extension("bindings.ts"));
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| failed(&err.to_string()))?;
            }
        }
        fs::write(&path, body).map_err(|err| failed(&format!("{}: {err}", path.display())))?;
        eprintln!("jb: bindings ts -> {}", path.display());
    }
    Ok(0)
}

fn delegate(name: &str, args: &[String]) -> Result<u8, CliError> {
    let path = tool_path(name)?;
    let status = Command::new(&path)
        .args(args)
        .status()
        .map_err(|err| failed(&format!("{}: {err}", path.display())))?;
    Ok(status.code().unwrap_or(1) as u8)
}

fn tool_path(name: &str) -> Result<PathBuf, CliError> {
    if let Ok(dir) = env::var("JB_TOOL_DIR") {
        let candidate = PathBuf::from(dir).join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    if let Some(found) = which(name) {
        return Ok(found);
    }
    Err(usage_err(&format!(
        "{name} was not found next to jb or on PATH"
    )))
}

fn which(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    for dir in env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn resolve_one(path: &Path) -> Result<PathBuf, CliError> {
    if path.is_file() {
        return Ok(path.to_path_buf());
    }
    if path.is_dir() {
        let main = path.join("main.jb");
        if main.is_file() {
            return Ok(main);
        }
        return Err(failed(&format!("{} has no main.jb", path.display())));
    }
    Err(failed(&format!("no such file {}", path.display())))
}

fn collect_jb(path: &Path) -> Result<Vec<PathBuf>, CliError> {
    if path.is_file() {
        return Ok(vec![path.to_path_buf()]);
    }
    if !path.is_dir() {
        return Err(failed(&format!("no such file {}", path.display())));
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(path).map_err(|err| failed(&format!("{}: {err}", path.display())))? {
        let entry = entry.map_err(|err| failed(&err.to_string()))?;
        let candidate = entry.path();
        if candidate.extension().and_then(|ext| ext.to_str()) == Some("jb") && candidate.is_file() {
            files.push(candidate);
        }
    }
    files.sort();
    if files.is_empty() {
        return Err(failed(&format!("{} has no .jb files", path.display())));
    }
    Ok(files)
}

fn parse_target(name: &str) -> Result<Target, CliError> {
    match name {
        "native" => host_target().map_err(|err| failed(&err)),
        "wasi" => Ok(Target::Wasm32Wasip1),
        "browser" => Ok(Target::Wasm32Unknown),
        other => Err(usage_err(&format!(
            "--target {other} is not native, wasi, or browser"
        ))),
    }
}

fn default_out(source: &Path, target: Target) -> PathBuf {
    let stem = source
        .file_stem()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("jb-out"));
    match target {
        Target::X86_64PcLinuxGnu => stem,
        Target::Wasm32Wasip1 | Target::Wasm32Unknown => stem.with_extension("wasm"),
    }
}

fn beside(out: &Path, name: &str) -> PathBuf {
    match out.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.join(name),
        _ => PathBuf::from(name),
    }
}

fn need<'a>(args: &'a [String], index: &mut usize, flag: &str) -> Result<&'a str, CliError> {
    let next = args
        .get(*index + 1)
        .ok_or_else(|| usage_err(&format!("{flag} needs a value")))?;
    if next.starts_with('-') {
        return Err(usage_err(&format!("{flag} needs a value")));
    }
    *index += 1;
    Ok(next)
}

fn diag_json(diag: &Diagnostic) -> DiagJson {
    DiagJson {
        code: diag.code.clone(),
        message: diag.message.clone(),
        line: diag.line + 1,
        column: diag.start + 1,
        end_line: diag.end_line + 1,
        end_column: diag.end + 1,
        suggestion: diag.fix_text.clone(),
    }
}

fn usage() -> String {
    format!(
        "\
jb {version}

usage:
  jb check <path> [--json]
  jb fmt <path> [--check]
  jb build <path> --target native|wasi|browser [-o <out>] [--emit-host ts|c|py|swift|kt] [--host-out <path>] [--emit-bindings ts] [--bindings-out <path>]
  jb pkg <args>
  jb lsp
  jb --version
  jb --help

exit codes:
  0  ok
  1  compile, check, or format failure
  2  usage error
",
        version = env!("CARGO_PKG_VERSION")
    )
}

fn usage_err(message: &str) -> CliError {
    CliError::Usage(message.to_string())
}

fn failed(message: &str) -> CliError {
    CliError::Failed(message.to_string())
}

enum CliError {
    Usage(String),
    Failed(String),
}

#[derive(Serialize)]
struct CheckJson {
    file: String,
    ok: bool,
    diagnostics: Vec<DiagJson>,
}

#[derive(Serialize)]
struct DiagJson {
    code: String,
    message: String,
    line: u32,
    column: u32,
    end_line: u32,
    end_column: u32,
    suggestion: Option<String>,
}
