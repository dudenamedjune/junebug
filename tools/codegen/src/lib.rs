//! LLVM text backend.
//!
//! `jb-ir` stays the only input. This crate writes LLVM IR and asks the system
//! clang to compile it, together with `rt/rt.c`, for one triple at a time.
//! It does not link libLLVM.
//!
//! Integer arithmetic in the text is the checked form: overflow intrinsics,
//! and `sdiv` / `srem` only after the zero and minimum-`Int` checks.
//! Float ops carry no fast-math flags. A NaN result is stored as the quiet
//! NaN `0x7ff8000000000000`.
//!
//! `--debug` emits DWARF `DICompileUnit`, `DIFile`, `DISubprogram`, and
//! `DILocation` metadata so native binaries map instructions back to `.jb`
//! lines. Controlled English is lowered before spans are recorded; those
//! span lines are mapped back onto the original `.jb` lines for `Say`,
//! `Remember`, and `From` pipelines. Wasm builds keep a `name` section
//! (Junebug function names, without the `jb.user.` prefix) and a sibling
//! `<output>.wasm.map` source map.

#![forbid(unsafe_code)]

mod bindings;
mod dbg_ir;
mod driver;
mod emit;
mod host;
mod source_lines;
mod wasm_map;

pub use bindings::program_bindings_ts;
pub use driver::{build_source, host_target, run_program, Artifact, BuildOpts, Run};
pub use emit::{emit_llvm, emit_llvm_with, CodegenError, EmitOpts, Target};
pub use host::{
    host_c_header, host_dts, host_kotlin, host_py, host_swift, HostLang, HOST_ABI_MAJOR,
    HOST_ABI_MINOR,
};
pub use source_lines::debug_source_line;

/// TypeScript bindings for a source file, compiled with `jb-ir`.
pub fn bindings_ts(source: &str, file_name: &str) -> Result<String, String> {
    let compiled = jb_ir::compile(source, file_name).map_err(|e| e.to_string())?;
    program_bindings_ts(&compiled.module).map_err(|e| e.to_string())
}
