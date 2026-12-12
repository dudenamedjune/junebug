//! `jb-codegen --target native --opt 2 --debug examples/01-hello/main.jb -o /tmp/jb-hello`

use jb_codegen::{build_source, host_target, BuildOpts, Target};
use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("jb-codegen: {err}");
            ExitCode::from(1)
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let mut target: Option<String> = None;
    let mut opt: Option<u8> = None;
    let mut debug = false;
    let mut out: Option<PathBuf> = None;
    let mut emit_ll: Option<PathBuf> = None;
    let mut file: Option<PathBuf> = None;
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--target" => target = Some(need(&mut it, "--target")?),
            "--opt" => {
                let raw = need(&mut it, "--opt")?;
                opt = Some(parse_opt(&raw)?);
            }
            "--debug" => debug = true,
            "-o" => out = Some(PathBuf::from(need(&mut it, "-o")?)),
            "--emit-ll" => emit_ll = Some(PathBuf::from(need(&mut it, "--emit-ll")?)),
            "--help" | "-h" => {
                println!(
                    "jb-codegen --target native|wasm32-wasip1|wasm32-unknown-unknown --opt 0|2 [--debug] [-o out] [--emit-ll file.ll] file.jb\n\
--debug  emit DWARF line info for .jb sources; wasm also writes a name section and <out>.wasm.map"
                );
                return Ok(());
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown flag {other}"));
            }
            other => {
                if file.is_some() {
                    return Err("only one source file".into());
                }
                file = Some(PathBuf::from(other));
            }
        }
    }
    let file = file.ok_or("missing source file")?;
    let out = out.ok_or("missing -o")?;
    let target = parse_target(&target.unwrap_or_else(|| "native".into()))?;
    let opts = BuildOpts {
        target,
        opt: opt.unwrap_or(0),
        debug,
        emit_ll,
        link_unused_crypto: false,
    };
    let artifact = build_source(&file, &opts, &out)?;
    eprintln!(
        "jb-codegen: {} opt {} debug {} -> {} ({} bytes)",
        artifact.triple,
        artifact.opt,
        artifact.debug,
        artifact.path.display(),
        artifact.bytes
    );
    Ok(())
}

fn need(it: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    it.next().ok_or_else(|| format!("missing value for {flag}"))
}

fn parse_opt(raw: &str) -> Result<u8, String> {
    match raw {
        "0" => Ok(0),
        "2" => Ok(2),
        other => Err(format!("--opt {other} is not 0 or 2")),
    }
}

fn parse_target(raw: &str) -> Result<Target, String> {
    match raw {
        "native" => host_target(),
        "x86_64-pc-linux-gnu" => Ok(Target::X86_64PcLinuxGnu),
        "wasm32-wasip1" | "wasm32-unknown-wasip1" | "wasm32-wasi" => Ok(Target::Wasm32Wasip1),
        "wasm32-unknown-unknown" | "wasm32-unknown" | "browser" => Ok(Target::Wasm32Unknown),
        other => Err(format!("unknown target {other}")),
    }
}
