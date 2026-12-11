//! Run the official WebAssembly spec tests (i64, f64, f64_cmp) on wasmtime.
//! This checks the engine against the spec suite. It is not a junebug result.

use std::collections::HashMap;
use std::path::Path;

use wast::core::{NanPattern, WastArgCore, WastRetCore};
use wast::parser::{self, ParseBuffer};
use wast::{QuoteWat, Wast, WastArg, WastDirective, WastExecute, WastInvoke, WastRet};
use wasmtime::{Engine, Func, Instance, Module, Store, Val};

pub struct SuiteStats {
    pub file: String,
    pub directives: u64,
    pub assert_return_pass: u64,
    pub assert_return_fail: u64,
    pub assert_trap_pass: u64,
    pub assert_trap_fail: u64,
    pub assert_invalid_pass: u64,
    pub assert_invalid_fail: u64,
    pub assert_malformed_pass: u64,
    pub assert_malformed_fail: u64,
    pub skipped: u64,
    pub failures: Vec<String>,
}

struct Host {
    engine: Engine,
    store: Store<()>,
    current: Option<Instance>,
    named: HashMap<String, Instance>,
}

pub fn run_file(path: &Path) -> SuiteStats {
    let src = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let buf = ParseBuffer::new(&src).unwrap_or_else(|e| panic!("lex {}: {e}", path.display()));
    let mut ast: Wast<'_> = parser::parse(&buf).unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
    let mut stats = SuiteStats {
        file: path.display().to_string(),
        directives: ast.directives.len() as u64,
        assert_return_pass: 0,
        assert_return_fail: 0,
        assert_trap_pass: 0,
        assert_trap_fail: 0,
        assert_invalid_pass: 0,
        assert_invalid_fail: 0,
        assert_malformed_pass: 0,
        assert_malformed_fail: 0,
        skipped: 0,
        failures: Vec::new(),
    };
    let engine = Engine::default();
    let mut host = Host {
        store: Store::new(&engine, ()),
        engine,
        current: None,
        named: HashMap::new(),
    };
    for directive in &mut ast.directives {
        step(&mut host, directive, &mut stats);
    }
    stats
}

fn explain(err: &wasmtime::Error) -> String {
    if let Some(trap) = err.root_cause().downcast_ref::<wasmtime::Trap>() {
        return trap.to_string();
    }
    let mut text = err.to_string();
    let mut cur = std::error::Error::source(&**err);
    while let Some(cause) = cur {
        text.push_str(" | ");
        text.push_str(&cause.to_string());
        cur = cause.source();
    }
    text
}

fn note(stats: &mut SuiteStats, msg: String) {
    if stats.failures.len() < 8 {
        stats.failures.push(msg);
    }
}

fn step(host: &mut Host, directive: &mut WastDirective<'_>, stats: &mut SuiteStats) {
    match directive {
        WastDirective::Module(wat) => match instantiate(host, wat) {
            Ok(()) => {}
            Err(e) => note(stats, format!("module failed to instantiate: {e}")),
        },
        WastDirective::AssertReturn { exec, results, .. } => {
            match exec_invoke(host, exec) {
                Ok(got) => {
                    if results_match(&got, results) {
                        stats.assert_return_pass += 1;
                    } else {
                        stats.assert_return_fail += 1;
                        note(
                            stats,
                            format!("assert_return mismatch got {got:?} expected {results:?}"),
                        );
                    }
                }
                Err(e) => {
                    stats.assert_return_fail += 1;
                    note(stats, format!("assert_return trapped: {e}"));
                }
            }
        }
        WastDirective::AssertTrap { exec, message, .. } => match exec_invoke(host, exec) {
            Err(e) => {
                if e.to_lowercase().contains(&message.to_lowercase()) {
                    stats.assert_trap_pass += 1;
                } else {
                    stats.assert_trap_fail += 1;
                    note(stats, format!("assert_trap message {message:?} not in {e}"));
                }
            }
            Ok(v) => {
                stats.assert_trap_fail += 1;
                note(stats, format!("assert_trap returned {v:?}, expected {message}"));
            }
        },
        WastDirective::AssertInvalid { module, message, .. } => {
            match module.encode() {
                Ok(bytes) => match Module::new(&host.engine, &bytes) {
                    Err(e) => tally_reject(&explain(&e), message, stats, true),
                    Ok(_) => {
                        stats.assert_invalid_fail += 1;
                        note(stats, format!("assert_invalid accepted a module ({message})"));
                    }
                },
                Err(e) => tally_reject(&e.to_string(), message, stats, true),
            }
        }
        WastDirective::AssertMalformed { module, message, .. } => match module.encode() {
            Err(e) => tally_reject(&e.to_string(), message, stats, false),
            Ok(bytes) => match Module::new(&host.engine, &bytes) {
                Err(e) => tally_reject(&explain(&e), message, stats, false),
                Ok(_) => {
                    stats.assert_malformed_fail += 1;
                    note(stats, format!("assert_malformed accepted a module ({message})"));
                }
            },
        },
        _ => stats.skipped += 1,
    }
}

fn tally_reject(actual: &str, expected: &str, stats: &mut SuiteStats, invalid: bool) {
    let ok = actual.to_lowercase().contains(&expected.to_lowercase());
    if invalid {
        if ok {
            stats.assert_invalid_pass += 1;
        } else {
            stats.assert_invalid_fail += 1;
            note(stats, format!("assert_invalid wanted {expected:?} got {actual}"));
        }
    } else if ok {
        stats.assert_malformed_pass += 1;
    } else {
        stats.assert_malformed_fail += 1;
        note(stats, format!("assert_malformed wanted {expected:?} got {actual}"));
    }
}

fn instantiate(host: &mut Host, wat: &mut QuoteWat<'_>) -> Result<(), String> {
    let bytes = wat.encode().map_err(|e| e.to_string())?;
    let module = Module::new(&host.engine, &bytes).map_err(|e| e.to_string())?;
    let instance = Instance::new(&mut host.store, &module, &[]).map_err(|e| e.to_string())?;
    if let Some(id) = wat.name() {
        host.named.insert(id.name().to_string(), instance);
    }
    host.current = Some(instance);
    Ok(())
}

fn exec_invoke(host: &mut Host, exec: &WastExecute<'_>) -> Result<Vec<Val>, String> {
    match exec {
        WastExecute::Invoke(inv) => invoke(host, inv),
        WastExecute::Wat(_) => Err("assert on a module literal, not an invoke".into()),
        WastExecute::Get { .. } => Err("global get is not used by these files".into()),
    }
}

fn invoke(host: &mut Host, inv: &WastInvoke<'_>) -> Result<Vec<Val>, String> {
    let instance = match &inv.module {
        Some(id) => host
            .named
            .get(id.name())
            .copied()
            .ok_or_else(|| format!("no module {}", id.name()))?,
        None => host.current.ok_or("no current module")?,
    };
    let func: Func = instance
        .get_func(&mut host.store, inv.name)
        .ok_or_else(|| format!("no export {}", inv.name))?;
    let mut args = Vec::with_capacity(inv.args.len());
    for arg in &inv.args {
        args.push(arg_val(arg)?);
    }
    let n = func.ty(&host.store).results().len();
    let mut results = vec![Val::I32(0); n];
    func.call(&mut host.store, &args, &mut results)
        .map_err(|e| explain(&e))?;
    Ok(results)
}

fn arg_val(arg: &WastArg<'_>) -> Result<Val, String> {
    match arg {
        WastArg::Core(WastArgCore::I32(v)) => Ok(Val::I32(*v)),
        WastArg::Core(WastArgCore::I64(v)) => Ok(Val::I64(*v)),
        WastArg::Core(WastArgCore::F32(v)) => Ok(Val::F32(v.bits)),
        WastArg::Core(WastArgCore::F64(v)) => Ok(Val::F64(v.bits)),
        other => Err(format!("unsupported arg {other:?}")),
    }
}

fn results_match(got: &[Val], expected: &[WastRet<'_>]) -> bool {
    if got.len() != expected.len() {
        return false;
    }
    got.iter().zip(expected).all(|(g, e)| ret_match(g, e))
}

fn ret_match(got: &Val, expected: &WastRet<'_>) -> bool {
    let core = match expected {
        WastRet::Core(core) => core,
        _ => return false,
    };
    match (got, core) {
        (Val::I32(g), WastRetCore::I32(e)) => g == e,
        (Val::I64(g), WastRetCore::I64(e)) => g == e,
        (Val::F32(bits), WastRetCore::F32(pat)) => nan_match_f32(*bits, pat),
        (Val::F64(bits), WastRetCore::F64(pat)) => nan_match_f64(*bits, pat),
        _ => false,
    }
}

fn nan_match_f64(bits: u64, pat: &NanPattern<wast::token::F64>) -> bool {
    match pat {
        NanPattern::Value(v) => bits == v.bits,
        NanPattern::CanonicalNan => (bits & 0x7fff_ffff_ffff_ffff) == 0x7ff8_0000_0000_0000,
        NanPattern::ArithmeticNan => {
            let exp = 0x7ff0_0000_0000_0000u64;
            let quiet = 0x0008_0000_0000_0000u64;
            (bits & exp) == exp && (bits & quiet) == quiet
        }
    }
}

fn nan_match_f32(bits: u32, pat: &NanPattern<wast::token::F32>) -> bool {
    match pat {
        NanPattern::Value(v) => bits == v.bits,
        NanPattern::CanonicalNan => (bits & 0x7fff_ffff) == 0x7fc0_0000,
        NanPattern::ArithmeticNan => {
            let exp = 0x7f80_0000u32;
            let quiet = 0x0040_0000u32;
            (bits & exp) == exp && (bits & quiet) == quiet
        }
    }
}

