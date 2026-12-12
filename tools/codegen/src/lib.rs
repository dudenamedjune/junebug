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

#![forbid(unsafe_code)]

mod driver;
mod emit;
mod host;

pub use driver::{build_source, host_target, run_program, Artifact, BuildOpts, Run};
pub use emit::{emit_llvm, CodegenError, Target};
pub use host::{
    host_c_header, host_dts, host_kotlin, host_py, host_swift, HostLang, HOST_ABI_MAJOR,
    HOST_ABI_MINOR,
};
