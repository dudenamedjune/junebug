# `jb-rt-crypto` security self-audit

This note records what `tools/rt-crypto` (`jb-rt-crypto` 0.2.0) was checked against, what the check found, and what it does not establish. It is a self-audit of this repository. It is not an independent cryptographic review.

The algorithm set is the one in `docs/adr/0002-post-quantum.md`. The default KEM is ML-KEM-768. The default signature is ML-DSA-65. Hybrid X25519 with ML-KEM-768 is specified there and is not implemented in this crate.

Toolchain for the run below: rustc 1.100.1 (`20ddd0171`, 2026-11-25), the `stable` channel in `tools/rust-toolchain.toml`.

## Primitives and crate versions

Resolved from `tools/Cargo.lock`. No dependency was added or bumped for this change.

| Primitive | Crate | Version | Features in this crate |
| --- | --- | --- | --- |
| BLAKE3-256 | `blake3` | 1.8.9 | `default-features = false`. The `pure` feature is off, so the crate's SIMD implementations and its `cc` / `cpufeatures` build are compiled. |
| SHA-3-256 | `sha3` | 0.12.0 | `default-features = false` |
| SHAKE256 | `shake` | 0.1.0 | `default-features = false` |
| HKDF-SHA3-256 | `hkdf` | 0.13.0 | `default-features = false`, via `SimpleHkdf::<Sha3_256>` |
| XChaCha20-Poly1305 | `chacha20poly1305` | 0.10.1 | `alloc` only. Pulls `chacha20` 0.9.1, `poly1305` 0.8.0, `aead` 0.5.2 |
| ML-KEM-768, ML-KEM-1024 | `ml-kem` | 0.3.7 | `alloc`, `zeroize` |
| ML-DSA-65, ML-DSA-87 | `ml-dsa` | 0.1.3 | `alloc`, `rand_core`, `zeroize` |
| SLH-DSA-SHAKE-256s | `slh-dsa` | 0.2.0 | default features (pkcs8 alloc, required on wasm) plus `zeroize` |
| Secret wipe | `zeroize` | 1.9.2, pinned | `alloc` |
| Compare | `subtle` | 2.6.1 | `default-features = false` |
| OS random | `getrandom` | 0.4.4 | host and `wasm32-wasip1` only. `wasm32-unknown-unknown` imports `jb_random` instead |

`unsafe` in this crate is denied at the crate root. The exceptions are `src/ffi.rs` (pointer reads and writes at the C boundary) and `src/random.rs` (the `jb_random` import on `wasm32-unknown-unknown`).

RustCrypto's own READMEs for `ml-kem`, `ml-dsa`, and `slh-dsa` say those crates have not had an independent audit. The ADR already records that, and the choice of RustCrypto over libcrux for ML-KEM gives up libcrux's hax / F\* proofs. This change does not add a proof.

## Known-answer tests

Each vector is one official case, checked through the same function the library exports (`hash`, `sha3`, `seal_with` / `open_with`, `kem_from_seed`, `encapsulate_with_message`, `decapsulate`, `sign_with_rnd`, `sign_slh`, `slh_keygen_from_seed`). The files are under `tools/rt-crypto/tests/vectors/`. The post-quantum cases are single tests taken from `usnistgov/ACVP-Server` commit `975de31eb83d87039ec88934fdc47d8c312b892d`. The ADR already ran the full prompts from that commit; this crate now locks one case per operation into `cargo test`. It does not re-run the whole prompt.

| Test | What it locks |
| --- | --- |
| `kat::blake3_official_vectors` | BLAKE3 team's official vectors. Input byte `i` is `i % 251`. First 32 bytes of the extended hash for lengths 0, 1, 1025 (past one 1024-byte chunk), and 2048. Unkeyed hashes go through `hash`. Keyed hashes use key `whats the Elvish word for friend` and `blake3::Hasher::new_keyed`. Keyed mode is not a junebug export. |
| `kat::sha3_256_fips_202_vectors` | FIPS 202 SHA3-256 of the empty string and of `abc`. Long message is XKCP `ShortMsgKAT_SHA3-256.txt` Len = 2040 bits (255 bytes, two blocks; the rate is 1088 bits). Digest `c11f3522a8fb7b3532d80b6d40023a92b489addad93bf5d64b23f35e9663521c`, also checked with Python `hashlib.sha3_256`. The XKCP long-message file URL was not available; this is a byte-aligned multi-block vector, not a multi-megabyte message. |
| `kat::xchacha20_poly1305_draft_vector_and_rejection` | draft-irtf-cfrg-xchacha-03 Appendix A.3.1 (there is no RFC for XChaCha20-Poly1305). Key, 24-byte nonce, AAD, plaintext, ciphertext, and tag match `seal_with` / `open_with`. A flipped AAD byte, a flipped tag byte, and a flipped ciphertext byte are all rejected, and no plaintext is returned. |
| `kat::ml_kem_768_fips_203_vectors` | ML-KEM-768 keyGen tgId 2 tcId 26 (`d \|\| z` → ek, dk). Encapsulation tgId 2 tcId 26 (`ek`, `m` → `c`, `k`). Decapsulation tgId 5 tcId 86 (`dk`, `c` → `k`). A one-byte flip of that ciphertext still decapsulates (implicit rejection) and the shared secret differs from `k`. |
| `kat::ml_kem_1024_fips_203_vectors` | ML-KEM-1024 keyGen tgId 3 tcId 51, encapsulation tgId 3 tcId 51, decapsulation tgId 6 tcId 96, plus the same implicit-rejection flip. |
| `kat::ml_dsa_65_fips_204_vector` | ML-DSA-65 sigGen, deterministic external pure, tgId 3 tcId 31. `sign_with_rnd` with 32 zero bytes (the hedged function, not a separate deterministic entry) matches the signature. Verify accepts it. A flipped signature byte, a flipped message byte, a flipped public-key byte, and a truncated signature are rejected. |
| `kat::ml_dsa_87_fips_204_vector` | ML-DSA-87, same shape, tgId 5 tcId 61. |
| `kat::slh_dsa_shake_256s_fips_205_vectors` | SLH-DSA-SHAKE-256s keyGen tgId 10 tcId 91 (`slh_keygen_internal` seeds → sk and pk). sigGen tgId 65 tcId 568: 1-byte message, 255-byte context, hedged `additionalRandomness`, signature 29792 bytes, through `sign_slh` with `Some(rnd)`. Verify accepts it. A flipped signature byte is rejected. |

Prompt SHA-256 values recorded by the ADR for those ACVP files, for anyone re-checking the source JSON:

- ML-KEM keyGen `3f9ce34f6c836c77958bad2729e837c3b213f44ac36c3065976e7acca6389523`
- ML-KEM encapDecap `998e22dfb12efb14ce9fdff911ca634b13612819a1806f25da69adba7e16db91`
- ML-DSA sigGen `447749d72817b211160d243311ce32302f3023e59c355b0f70be2bd3e9e7830d`
- SLH-DSA keyGen `bce170976f257ee3dfc8c54ea46722ccb553539847daa6d8048f0216cc28b51c`
- SLH-DSA sigGen `afa673eacdf0aec53512a159159b7632684adfcd0d88f8640a7f6f5796aacdc8` (expected-results file sha256 `71e8e0f7e4b0cfd1747314299204d9d4d50968d200a4ae873921eaa7aabeaad1`, 32,595,492 bytes)

Existing round-trips (`aead`, `kem`, `sign`, `hash`, `ffi::tests::prove_signs_and_seals`) still run. They are random, not known-answer tests.

## FFI boundary

Every `extern "C"` entry point:

`jb_fill_random`, `jb_crypto_random`, `jb_crypto_wipe`, `jb_secret_eq`, `jb_crypto_seal`, `jb_crypto_open`, `jb_crypto_kem_keygen`, `jb_crypto_encapsulate`, `jb_crypto_decapsulate`, `jb_crypto_signer_keygen`, `jb_crypto_sign`, `jb_crypto_verify`, `jb_crypto_hash`, `jb_crypto_sha3`, `jb_crypto_shake`, `jb_crypto_derive`, `jb_crypto_prove`.

Status codes: 0 ok, 1 rejected, 2 bad length, 3 null, 4 bad kind, 5 internal. `jb_crypto_verify` returns 1, 0, or -1 on a null pointer. `include/jb_rt_crypto.h` now states this, including status 5 and `jb_crypto_prove`.

### Findings and what changed

1. A panic inside a primitive could unwind across the C boundary. Every entry point except the two random functions is now wrapped in `catch_unwind`. A caught panic returns status 5 and does not unwind into the caller. `jb_fill_random` and `jb_crypto_random` still panic with `the operating system returned no random bytes` (JB5000) when the OS returns no bytes. That panic is the documented failure of the random source, and those two functions are not wrapped.
2. `jb_crypto_sign` called `sign`, which panics if `ml-dsa`'s deprecated `ExpandedSigningKey::from_expanded` panics. `from_expanded` does not validate the key. `BitUnPack` uses `assert!` (not `debug_assert!`) on coefficient bounds, so a malformed expanded key panics in release builds too. The FFI path now calls `sign_fallible`, which catches that panic and returns `CryptoError::Internal` (status 5). The Rust `sign` function still panics, because a Rust caller assembled the key. An all-`0xFF` expanded ML-DSA-65 key and an all-`0xFF` ML-DSA-87 key both return status 5, leave the output buffer untouched, and do not unwind.
3. Key generation and signing checked the output buffer only after the operation. A short SLH-DSA buffer would still have run keygen or a sign. Output capacity, null outputs, and overlap of the two output ranges are now checked first. Overlap is status 2. Nothing is written, and the caller's length words stay as they were. A null output is status 3 even when the other buffer is also short.
4. `jb_crypto_shake` and `jb_crypto_derive` of `usize::MAX` could ask the allocator for a buffer that size. An allocation failure aborts, and `catch_unwind` does not catch an abort. SHAKE now rejects a length above `isize::MAX` and a `try_reserve_exact` failure as a bad length, before the XOF runs. HKDF rejects a length above 255×32 (`DERIVE_MAX`, RFC 5869) before it allocates.
5. `write_out` used `copy_nonoverlapping`. The source is a fresh `Vec` today, so it did not alias. It now uses `ptr::copy`, which is defined if a future caller ever aliases that source with the output.
6. Input/output overlap (sealing into the plaintext buffer, hashing into the message buffer) is defined: the input is consumed into a new buffer before the output is written. Tests cover both and expect success, not rejection.

Negative tests in `src/ffi_neg.rs` cover every entry point: null with a non-zero length, zero length, undersized outputs (sentinel `0xA5` unchanged), wrong key and ciphertext lengths, bad kinds, overlapping outputs, the malformed ML-DSA keys above, `usize::MAX` for SHAKE and HKDF, and `jb_crypto_prove` inside `catch_unwind`. A direct `guard(|| panic!(...))` returns status 5.

`panic = abort` builds cannot catch a panic. The ADR's measurement profile uses abort. This crate's `Cargo.toml` does not set it. Status 5 exists only when unwinding is enabled.

A full-length SLH-DSA signing key is not structurally checked beyond its length (`try_from` accepts any 128 bytes). The negative tests do not sign such a buffer: signing it is a multi-minute operation, and a short output is rejected before that work starts. A 128-byte buffer that is the wrong key still "signs" if the caller asks it to.

`from_expanded` only trips the coefficient-bound assert. A key that passes that assert is not a fully decoded FIPS 204 private key. This crate does not implement `skDecode` validation beyond that catch.

## Zeroization

`SecretBytes`, `SigningKey`, and `DecapsulationKey` wipe in `Drop` through `zeroize` 1.9.2. `Debug` and `Display` stay redacted.

These temporaries are `zeroize::Zeroizing`, so a drop on the error path wipes them too:

- the XChaCha20 nonce inside `seal`
- the ML-KEM keygen seed and the encapsulation message
- the 32-byte ML-DSA `rnd` and the SLH-DSA keygen seeds
- the HKDF output buffer, including when `expand` fails

`chacha20poly1305` 0.10.1 checks the Poly1305 tag before `apply_keystream`. A rejected `open` does not produce plaintext. The cipher zeros its key on drop.

Tests that observe a wipe do it on a live buffer, before the allocation is freed: a patterned `SecretBytes`, and a patterned signing key and decapsulation key of every kind (`secret::tests::every_secret_kind_wipes_a_known_pattern`, plus the existing drop tests). This audit does not read freed memory. That would be undefined behavior, and it would not prove the compiler kept the stores.

On an FFI error the output buffer and `*out_len` are left unchanged, because the check happens before the write.

`zeroize` 1.9.2 does not lower to one shape on every target. The ADR measured it: on x86-64 a slice wipe is a non-volatile `memset` plus an empty `asm` barrier; on wasm the volatile stores lower to `i32.store8` with no volatile bit in the text. A browser JIT can drop those stores. This change does not re-measure that IR.

## Dependency hygiene

`cargo clippy -p jb-rt-crypto --all-targets -- -D warnings` is clean on rustc 1.100.1.

`cargo audit` 0.21.2 cannot load the current RustSec database: advisory `RUSTSEC-2026-0209` uses CVSS 4.0, which that release rejects while parsing the database, so it never reaches this crate's tree. `cargo-audit` 0.23.0 loaded 1641 advisories and scanned `tools/Cargo.lock` (199 crates). It exited 0. The only hit is an allowed warning, `RUSTSEC-2024-0436`: `paste` 1.0.15 is unmaintained, with no fixed upgrade. That crate is reached from `jb-tokens` through `tokenizers` 0.22.2. It is not in the `jb-rt-crypto` tree (`cargo tree -p jb-rt-crypto` does not list it). No vulnerability advisory matched this crate or the rest of the lock. This crate's lock entries were not changed. Checksums in `Cargo.lock` are the supply-chain control this repository has. There is no signature attestation, no reproducible-build witness, and no vendor review of the crates.io artifacts beyond those checksums.

No new `unsafe` was added outside `src/ffi.rs`. The FFI `unsafe` blocks are the pointer conversions, `ptr::copy`, and the length-word store.

## What this does not establish

An independent third-party cryptographic audit is still required before treating this crate as reviewed. In particular, none of the following was done here:

- Side-channel or timing analysis on the target CPUs. The ADR's dudect numbers are from an earlier spike on different builds. This change adds no new cycle measurements. BLAKE3 is not built with the `pure` feature. Nothing here claims constant time.
- Formal verification of the primitives or of this crate's wrappers. ML-KEM in this crate is RustCrypto, which does not carry libcrux's F\* proofs.
- A full ACVP or C2SP campaign inside `cargo test`. One case per operation is pinned. The ADR's earlier full-prompt run is a different artifact and is not re-executed by this crate's tests.
- Validation that an expanded ML-DSA key is a real `skDecode`, or that an SLH-DSA signing key is anything but 128 bytes.
- Proof that `zeroize` stores survive LTO, a browser JIT, or a `panic = abort` build.
- Supply-chain attestation beyond `Cargo.lock` checksums.
- Review of the other junebug crates. This note covers `tools/rt-crypto` only.

## Verification

Commands, from `tools/`, on rustc 1.100.1:

- `cargo test -p jb-rt-crypto`: 39 passed, 0 failed, 0 ignored, 0 measured, 0 filtered. Finished in 3.43s. That count includes the eight known-answer tests above (both SLH-DSA-SHAKE-256s operations), the FFI negative tests, and the existing round-trips. Doc-tests: 0.
- `cargo clippy -p jb-rt-crypto --all-targets -- -D warnings`: clean.
- `cargo audit` 0.23.0: exit 0. One allowed unmaintained warning (`paste` 1.0.15, `RUSTSEC-2024-0436`) outside this crate's tree. No vulnerability advisories.
