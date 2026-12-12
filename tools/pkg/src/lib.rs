#![forbid(unsafe_code)]

//! Post-quantum package manager for junebug.
//!
//! A package digest is BLAKE3-256 and SHA-3-256 of one canonical encoding of
//! the package tree. ML-DSA-65 signs the raw concatenation of those two
//! digests, BLAKE3 then SHA-3-256, not the hex. An offline SLH-DSA-SHAKE-256s
//! root signs the ML-DSA-65 release verifying key and signs revocations. The
//! root does not sign packages. A release key stays valid until a revocation
//! signed by a root still on file names it.

mod diagnostic;
mod hash;
mod hexutil;
mod lock;
mod manifest;
mod resolve;
mod trust;
mod version;

pub mod cli;

pub use diagnostic::{Diagnostic, Report};
pub use hash::Digests;
pub use lock::{parse_lock, write_lock, Lock, Locked};
pub use manifest::{init, load_manifest, parse_manifest_str, Dep, DepSource, Kind, Manifest};
pub use resolve::resolve;
pub use trust::{
    generate_release, generate_root, load_cert, load_release_public, load_release_secret,
    load_revocation, load_root_secret, load_roots, sign_lock, sign_release_cert, sign_revocation,
    verify, write_cert, write_release_public, write_release_secret, write_revocation,
    write_root_public, write_root_secret, ReleaseCert, ReleasePublic, ReleaseSecret, Revocation,
    RootPublic, RootSecret,
};
pub use version::Version;
