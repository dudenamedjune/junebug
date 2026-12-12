//! Post-quantum runtime for junebug (`jb-rt-crypto`).
//!
//! This is a second staticlib beside `jb-rt`. A program that does not call
//! `crypto` does not link it. The algorithms and the crate versions are the
//! ones in `docs/adr/0002-post-quantum.md`.
//!
//! The default KEM is ML-KEM-768. The default signature is ML-DSA-65.
//! `crypto.hybrid` (X25519 with ML-KEM-768) is specified and not built here:
//! whether that module ships in v1 is still open.
//!
//! Secrets are [`SecretBytes`], [`SigningKey`], and [`DecapsulationKey`].
//! Their `Debug` and `Display` are redacted. Drop calls `zeroize` 1.9.2.
//! Comparison is [`secret_eq`], the xor/or accumulator, exported to C as
//! `jb_secret_eq`.

#![deny(unsafe_code)]

mod aead;
mod error;
mod ffi;
mod hash;
mod kem;
mod kinds;
mod random;
mod secret;
mod sign;

pub use aead::{open, seal, AEAD_KEY_LEN, AEAD_NONCE_LEN, AEAD_OVERHEAD, AEAD_TAG_LEN};
pub use error::CryptoError;
pub use hash::{derive, hash, sha3, shake, DIGEST_LEN};
pub use kem::{decapsulate, encapsulate, kem, EncapsulationKey};
pub use kinds::{KemKind, SignerKind};
pub use random::fill_random;
pub use secret::{secret_eq, wipe, DecapsulationKey, SecretBytes, SigningKey};
pub use sign::{sign, signer, verify, VerifyingKey};

#[cfg(test)]
mod kat;

/// Draw `count` bytes from the operating system.
///
/// A failure panics with `the operating system returned no random bytes`
/// (JB5000). The program does not pass a seed.
pub fn random(count: usize) -> SecretBytes {
    SecretBytes::random(count)
}
