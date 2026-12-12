# Post-quantum

spec: 0.3.0

sources: SPEC.md §8.4, §9.6, §9.7, §10.2, §10.6, §12.3, §12.4, §14, tools/rt-crypto/src/lib.rs, tools/rt-crypto/src/kinds.rs, tools/pkg/src/lib.rs, tools/pkg/src/manifest.rs, tools/codegen/src/driver.rs, tools/ir/src/ir.rs, tools/ir/src/verify.rs, tools/ir/tests/golden/01-hello.ir, changes/JCP-0009.md

- [SPEC.md](../../SPEC.md)
- [Targets](0001-targets.md)
- [JCP-0009](../../changes/JCP-0009.md)

This record decides the cryptographic surface.

It does not change SPEC.md.

It does not change the grammar.

## Implementation

`jb-rt-crypto` is the crate in `tools/rt-crypto`.

`jb-codegen` is the crate in `tools/codegen`.

`jb-codegen` links `libjb_rt_crypto.a` when the LLVM text contains `@jb_rt_crypto_prove` or `@jb_crypto_` (`references_crypto` in `tools/codegen/src/driver.rs`).

Hello and words do not contain those names.

`hello_and_words_do_not_grow_when_crypto_is_linked` in `tools/codegen/tests/execute.rs` passes the unused archive on the link line.

Those two programs stay the same size on linux `x86_64-pc-linux-gnu`, `wasm32-wasip1`, and `wasm32-unknown-unknown`.

The growth is 0 bytes.

Hello's golden IR is still `tools/ir/tests/golden/01-hello.ir`.

The byte counts for keys and signatures below are the sizes from the standards.

The compiled sizes and the times in [Measurements](#measurements) are from `spikes/jcp-0009`.

Those rows are the measurements that chose the crates.

They are not the file sizes from `jb-codegen`.

The runtime defaults, from `tools/rt-crypto/src/lib.rs` and `tools/rt-crypto/src/kinds.rs`:

| job | implemented |
| --- | --- |
| KEM | ML-KEM-768. `KemKind::default`. ML-KEM-1024 is the other named set |
| signature | ML-DSA-65. `SignerKind::default`. ML-DSA-87 is the other named set |
| root | SLH-DSA-SHAKE-256s. packages and releases stay ML-DSA-65 |
| cipher | XChaCha20-Poly1305 |
| hashes | BLAKE3, SHA-3-256, SHAKE256, HKDF-SHA3-256. each digest this module returns is 32 bytes, except SHAKE256, which takes a length |
| lockfile | BLAKE3-256 and SHA-3-256 of one canonical package encoding. ML-DSA-65 signs the raw concatenation, BLAKE3 then SHA-3-256, not the hex (`tools/pkg/src/lib.rs`) |

`crypto.hybrid` is X25519 with ML-KEM-768.

It is specified.

`jb-rt-crypto` does not build it.

Whether that module ships in v1 is still open.

`jb-pkg` rejects install and build script keys with JB4003.

The message is `install and build scripts are not allowed.`

The keys are `build`, `build-script`, `install`, `install-script`, `postinstall`, `preinstall`, `prepare`, `script`, and `scripts` (`tools/pkg/src/manifest.rs`).

SPEC §12.3 already says there is no install script and no build-time code execution.

SPEC §11.5 still defines JB4003 as unknown module.

Numbering this ban as JB4003 in SPEC §12.4 will be proposed.

This record does not make that edit.

## Decision

The standard library module is `crypto`.

The default surface is post-quantum only.

`crypto.hybrid` is the one opt-in, and it is X25519 with ML-KEM-768.

A program that does not call `crypto` or `crypto.hybrid` does not link the code.

Hello and words stay on that side of the line.

## Default surface

Asymmetric algorithms, and no others:

| name | standard | role |
| --- | --- | --- |
| ML-KEM-768 | FIPS 203 | key encapsulation, category 3 |
| ML-KEM-1024 | FIPS 203 | key encapsulation, category 5 |
| ML-DSA-65 | FIPS 204 | signatures, category 3. packages and releases are signed with this one |
| ML-DSA-87 | FIPS 204 | signatures, category 5 |
| SLH-DSA-SHAKE-256s | FIPS 205 | the root that signs release keys |

ML-KEM-512, ML-DSA-44, and the other eleven SLH-DSA parameter sets are not names in the module.

FIPS 203 recommends ML-KEM-768.

A program that does not name a set gets that recommendation: ML-KEM-768 and ML-DSA-65.

That is `KemKind::default` and `SignerKind::default` in `tools/rt-crypto/src/kinds.rs`.

Packages and releases are ML-DSA-65.

The fast SLH-DSA sets exist to sign often.

The root signs a release key rarely, so the small signature set is the one that is named.

The one authenticated cipher is XChaCha20-Poly1305.

The measurement is why.

AES-256-GCM was faster on this host and slower on wasm32.

Key 32 bytes, nonce 24 bytes, tag 16 bytes.

The one key-derivation function is HKDF-SHA3-256.

The hashes are SHA-3-256, SHAKE256, and BLAKE3.

Each digest the module returns is 32 bytes, except SHAKE256, which takes a length.

Random bytes come from the operating system.

The program does not pass a seed.

There is no RSA.

There is no ECDSA.

There is no Ed25519.

Those words are not reserved.

Written as a name the module does not export, they are JB2005, the existing unknown-name code.

A user type that happens to be called `Ed25519` is an ordinary type.

It does not sign.

## Why this cipher

The program does not pass a nonce.

`seal` draws 24 bytes and returns one `Bytes` value: nonce, then ciphertext, then the 16-byte tag.

`open` takes that value back.

A repeated nonce breaks XChaCha20-Poly1305.

The spike sealed two different 16-byte plaintexts under one nonce and checked that the xor of the ciphertexts equals the xor of the plaintexts.

The same check on AES-256-GCM passed too.

Both ciphers lose confidentiality when a nonce is reused.

AES-GCM-SIV would survive that, and it is not in this surface.

The choice between the two ciphers is the speed on the two release targets, the binary size, and the nonce width.

On this host AES-NI is present (`aes` in `/proc/cpuinfo`).

Inside `wasm32-wasip1` it is not.

`seal` of 16 bytes, mean of 12800 calls:

| target | XChaCha20-Poly1305 | AES-256-GCM |
| --- | --- | --- |
| x86-64 | 1070.1 ns (stdev 41.4) | 220.8 ns (stdev 15.9) |
| wasm32-wasip1 | 447.9 ns (stdev 30.6) | 2585.0 ns (stdev 257.1) |

`seal` of 1024 bytes, same count:

| target | XChaCha20-Poly1305 | AES-256-GCM |
| --- | --- | --- |
| x86-64 | 2243.5 ns (stdev 32.8) | 1107.9 ns (stdev 36.0) |
| wasm32-wasip1 | 3877.3 ns (stdev 252.3) | 26060.3 ns (stdev 2062.4) |

Stripped wasm file size: XChaCha20-Poly1305 111643 bytes, AES-256-GCM 121544 bytes.

Native text size: 383305 and 383845 bytes.

AES-256-GCM is about five times faster on this host for a short message, and about six times slower on wasm for a 1024-byte message.

wasm32 is a release target.

The cipher `seal` calls is the one that is fast there.

The nonce it draws is 24 bytes.

SP 800-38D caps one key at 2^32 messages when a 12-byte nonce is chosen at random.

A stored counter would need a place to live across processes, and junebug has no such place.

One cipher.

## Hybrid

`use crypto.hybrid` is the opt-in.

The default module does not export it.

Whether v1 includes the module, or it waits for a TLS stack, is open.

The construction is the X25519MLKEM768 layout from RFC 10024.

Encapsulation key, 1216 bytes: the ML-KEM-768 encapsulation key, then the X25519 public key.

Ciphertext, 1120 bytes: the ML-KEM-768 ciphertext, then the X25519 public key.

Shared secret, 64 bytes: the ML-KEM shared secret, then the X25519 shared secret.

No further mix.

A program that wants 32 bytes calls `derive` on those 64.

This module does not speak TLS.

It produces the key-agreement bytes that hybrid TLS already concatenates.

The handshake, the record layer, and the certificate path are not in the standard library.

X25519 exists only here.

A program that wants X25519 without ML-KEM cannot spell it.

## Secrets

`SecretBytes` is the opaque byte string.

`SigningKey` and `DecapsulationKey` are the secret key types.

`crypto.hybrid` has its own `DecapsulationKey`.

It is a different type, so it cannot be passed to `crypto.decapsulate`.

There is no type named `Secret`.

A second wrapper around the same bytes would be a second way to hold them.

The rules below apply to every secret value, and to any struct or enum that contains one.

Containment is the same walk SPEC §14.3 already uses for a `Float` inside a key: a stored field, an enum payload, a `List`, a `Map`, a `Set`, an `or`-type, and a derived `let`.

A secret value is not `Equatable`.

`is` and `is not` are JB2003, the same code a function already gets.

The only compare is `.equals` on the same concrete type.

A `SigningKey` and a `DecapsulationKey` are not the same type, so `.equals` does not cross them.

`.equals` is a runtime call, `jb_secret_eq`.

Equal lengths compare every byte.

The loop is xor and or, with no early return.

Different lengths return false before that loop.

The length is public. `count` is a field. Key sizes are fixed by the parameter set.

A secret value is not `Describable`.

`.description`, interpolation, and `print` are JB2021.

`print` of a secret goes through `.description`, so one code covers it.

`expect` uses `is` (§9.9), so a test compares secrets with `.equals`.

A secret value is not `Plain`.

It cannot sit in a `std.store` state, because that state has to be `Plain` (§14.5).

§10.6 may memoize a pure call by structural equality.

A secret has no `is`.

A call whose argument contains a secret is not memoized.

Public values stay ordinary.

`Bytes`, `EncapsulationKey`, and `VerifyingKey` are `Plain` and `Equatable`.

`.description` of `Bytes` is lowercase hex.

`Bytes.parse` of that hex returns the same bytes.

`VerifyingKey.bytes` and `EncapsulationKey.bytes` return `Bytes`.

A signing key and a decapsulation key have no `.bytes`.

## Zeroing

Secrets live in `jb-rt-crypto`, behind the same reference count as any other value (§10.2).

The count hits zero, and the drop zeros the bytes.

The IR crate stays `forbid(unsafe_code)`.

The drop is the one unsafe block, in the runtime crate, and it is the `zeroize` crate (1.9.2) rather than a loop this project invents.

`zeroize` 1.9.2 does not lower to one shape on every target.

On x86-64, `Zeroize` for a slice is `ptr::write_bytes` plus an empty `asm!` that names the pointer (`options(readonly, nostack, preserves_flags)`).

The write is not volatile.

The barrier is what keeps the pointer live.

On `wasm32`, stable Rust has no `asm!`, and the same trait uses `write_volatile`.

The spike compiled `SecretBytes`'s drop at `-C opt-level=2` and kept the LLVM IR and the assembly.

A 32-byte array that implements `Zeroize` still has 32 `store volatile i8 0` after that pass, on both targets.

A plain array of the same size, dropped with ordinary stores, keeps none of them.

On x86-64 the assembly is 32 `movb $0`.

On `wasm32-wasip1` those volatile stores lower to `i32.store8`.

The wasm text has no volatile bit.

A slice wipe on x86-64 is `llvm.memset` with `i1 false`, then the empty asm.

It is not `llvm.memset` with `i1 true`.

The excerpts are `spikes/jcp-0009/evidence/zeroize-native.ll`, `zeroize-native.s`, `zeroize-wasm.ll`, and `zeroize-wasm.s`.

This record does not turn LTO on.

The ADR's release build is already clang `-O2`.

`tools/ir` has no `ConstSecret`.

A secret is the result of a runtime call.

The verifier rejects `Show` when the operand contains a secret.

The verifier rejects `CmpEq` and `CmpNe` on a secret.

`SecretEq` is the only compare, and it lowers to `jb_secret_eq`, not to `icmp`.

`check_op` in `tools/ir/src/verify.rs` is where those rejects land.

This record does not edit that file.

## What gets linked

`jb-rt` stays the runtime the targets ADR already specified.

Crypto is not in it.

`jb-rt-crypto` is a second staticlib.

`jb-codegen` adds it to the link line only when the typed IR contains a call in module `crypto` or `crypto.hybrid`.

Hello's golden IR calls `jb_print` and nothing else (`tools/ir/tests/golden/01-hello.ir`).

Words is the same kind of program.

Neither link line names `jb-rt-crypto`.

That is the size claim for programs that do not use crypto.

The spike measured it.

A Rust hello and a Rust hello that lists `libcrux-ml-kem` 0.0.13, `ml-kem` 0.3.7, `ml-dsa` 0.1.3, `slh-dsa` 0.2.0, `chacha20poly1305` 0.10.1, and `aes-gcm` 0.10.3, and never names them, have the same text size.

Native text 320492 bytes, file 336240 bytes, delta 0.

`wasm32-wasip1` file 51946 bytes, delta 0.

`nm` of the unstripped native pair, 1096 symbols each, matches none of `libcrux_ml_kem`, `libcrux_ml_dsa`, `ml_kem`, `ml_dsa`, `slh_dsa`, `chacha20`, `aes_gcm`, `poly1305`, `aes256`, `MlKem`, or `MLDSA`.

clang 18.1.3 linking `hello.c` with `-O2 -ffunction-sections -fdata-sections -Wl,--gc-sections` is text 1285, file 15904.

The same link plus an unreferenced `libkem_touch.a` (libcrux ML-KEM-768, file 27187582 bytes, because the archive contains libstd) is the same text 1285 and the same file 15904.

A `hello_touch.c` that calls `jb_crypto_touch` links to text 792765, file 4917160, and prints `hello 0`.

The archive is pulled when the symbol is used, and it is dropped when the symbol is not.

Inside `jb-rt-crypto` the link is one library.

The whole RustCrypto surface, on `wasm32-wasip1`, is a file of 171457 bytes.

Hello is 51946.

The delta is 119511 bytes, and a program pays it when the IR names `crypto`.

A split that puts libcrux on ML-KEM and ML-DSA and RustCrypto on SLH-DSA is a wasm file of 519379 bytes.

One library, the smaller one.

## Which code is bound

The runtime binds crates.

It does not implement these algorithms.

| job | crate | what is known about it |
| --- | --- | --- |
| ML-KEM | RustCrypto `ml-kem` 0.3.7 | no independent audit. smaller and faster on encapsulate and decapsulate than libcrux 0.0.13 on both targets measured below. the cost is giving up libcrux's hax and F\* proofs of the portable field arithmetic, NTT, and serialization |
| ML-DSA | RustCrypto `ml-dsa` 0.1.3 | same cost. faster to sign and to verify than libcrux 0.0.13 on both targets. libcrux is faster to generate a key |
| SLH-DSA | RustCrypto `slh-dsa` 0.2.0 | no proof and no independent audit. `cargo search libcrux --limit 15` on 2026-12-11 lists `libcrux-ml-kem` 0.0.13 and does not list an SLH-DSA crate. `cargo search libcrux-slh-dsa --limit 5` returns other crates. the root's algorithm is the one with the weakest evidence |
| XChaCha20-Poly1305 | RustCrypto `chacha20poly1305` 0.10.1 | the secret-dependent paths are bitwise |
| SHA-3, SHAKE, HKDF | RustCrypto `sha3` and `hkdf` | HKDF-SHA3-256 is HMAC-SHA3-256 |
| BLAKE3 | the `blake3` crate | 32-byte output |
| random | `getrandom` on the host; WASI `random_get` on `wasm32-wasip1`; import `jb_random` on `wasm32-unknown-unknown` | the browser loader fills `jb_random` from `crypto.getRandomValues` |

PQClean is not linked.

It is C, and a second language in the runtime is a second runtime.

One family, so SLH-DSA and ML-KEM come from the same link.

libcrux stays the verified alternative the measurement compared, and it is not what `jb-rt-crypto` links.

Its portable backend is what the spike built.

Enabling `simd256` printed `check ok simd true` and did not change the times past the noise: ML-KEM-768 keygen 19571.0 ns against 19942.1 ns portable, encapsulate 17794.5 ns against 17710.9 ns.

This record does not turn AVX2 on.

Versions are pinned in `Cargo.lock` when the crate is added.

They are not pinned in the spec.

`jb_fill_random` is the one runtime function behind `crypto.random`, `seal`, key generation, `encapsulate`, and `sign`.

The browser import is `jb_random`, next to the `jb_print` import the targets ADR already uses for `wasm32-unknown-unknown`.

If the operating system returns no bytes, the runtime panics with JB5000 and the message `the operating system returned no random bytes`.

That is a broken machine.

It is not an `or`-type the program matches on.

## Calls that draw random bytes

These need the `random` capability, or JB4001:

`random`, `seal`, `kem`, `signer`, `encapsulate`, `sign`, and the same operations in `crypto.hybrid`.

`sign` is hedged.

FIPS 204 and FIPS 205 both draw a per-signature seed so two signatures of one message are not a deterministic function of the key alone.

One mode.

A deterministic sign is not also offered.

`open`, `decapsulate`, `hash`, `sha3`, `shake`, `derive`, and `verify` do not draw random bytes.

They do not need the capability.

`decapsulate` of a ciphertext with the right length always returns a `SecretBytes`.

ML-KEM does not tell the caller whether the sender was honest.

A ciphertext of any other length is `CryptoError.badLength`.

`encapsulate` checks the encapsulation key first.

FIPS 203 rejects a key whose coefficients are not in `0..3329`.

RustCrypto's `EncapsulationKey::new` returns that rejection.

libcrux's `validate_public_key` returns false, and its `encapsulate` still produced a ciphertext of 1088 bytes and a shared secret of 32 bytes on the first CCTV modulus line.

The runtime calls the check and returns `CryptoError.rejected`.

It does not encapsulate a key that failed it.

`open` of a bad tag is `CryptoError.rejected`, and it does not return plaintext.

`verify` of a bad signature, including a wrong length, is `false`.

FIPS 204 requires that length check.

It is not a panic.

## Supply chain

`junebug.lock` today records a sha-256 of each dependency's canonical trees (§12.3).

This record changes that line to two digests of the same bytes.

BLAKE3-256, 32 bytes, written as 64 hex characters.

SHA-3-256, 32 bytes, written as 64 hex characters.

The signature is ML-DSA-65 over the raw concatenation of those two digests, BLAKE3 then SHA-3-256, not over the hex.

A checker recomputes both.

A mismatch of either digest, or a signature that does not verify, is JB4006.

The message names the file.

SHA-3-256 stays in `crypto` for programs and for HKDF.

The lockfile uses it as well, because a NIST hash of the trees is what a checker that does not link BLAKE3 can recompute, and the signature already covers that hash.

Each lock entry carries the two digests, the ML-DSA-65 signature, the signer's ML-DSA-65 verifying key, and the SLH-DSA-SHAKE-256s signature of that verifying key by the current root.

The root verifying key is 64 bytes.

It lives in `tools/trust/root.slh` when a person generates it.

That file is not in this change.

No root key has been generated.

The rules below are what that file will follow.

The root is an offline SLH-DSA-SHAKE-256s key.

It signs ML-DSA-65 release verifying keys.

It does not sign packages.

A package, a lock entry, and a compiler release are signed by the current release key.

A new release key is signed by the current root before it signs anything.

The previous release key stays valid until the root signs a revocation.

A revocation names the release verifying key, or the SHA-3-256 of that key, and is itself an SLH-DSA signature by the root.

A checker that sees a revocation refuses artifacts signed by that release key.

A compromised root is replaced by a new `tools/trust/root.slh` that a person commits.

The network does not rotate the root.

Old root public keys stay in the file, in a list, so an artifact signed under them still verifies.

A root leaves that list only by a commit.

A compiler release is the same two digests, an ML-DSA-65 signature by the current release key, and the same chain back to a root still in the file.

Packages, lockfiles, and compiler releases use one signature algorithm.

ML-DSA-87 stays available to programs.

The toolchain does not use it.

The root is the category-5 key, and it is hash-based so a break in the lattice schemes is answered by signing a new release key, or by a person replacing the root file.

A signature that does not verify is JB4006.

There is no registry in 0.2.0 (§2.2), and this record does not add one.

`jb-pkg` signs a path dependency the same way: BLAKE3-256 and SHA-3-256, then ML-DSA-65 over the raw concatenation.

This repo has no `junebug.lock` today, so nothing in the tree fails that check.

## Sizes

These are the byte counts from the standards.

They are not measurements of a junebug binary.

| algorithm | public | secret | on the wire |
| --- | --- | --- | --- |
| Ed25519 (RFC 8032) | 32 | 32 | 64 signature |
| X25519 (RFC 7748) | 32 | 32 | 32 shared secret |
| ML-KEM-768 (FIPS 203 Table 3) | 1184 | 2400 | 1088 ciphertext, then a 32-byte shared secret |
| ML-KEM-1024 (FIPS 203 Table 3) | 1568 | 3168 | 1568 ciphertext, then a 32-byte shared secret |
| ML-DSA-65 (FIPS 204 Table 2) | 1952 | 4032 | 3309 signature |
| ML-DSA-87 (FIPS 204 Table 2) | 2592 | 4896 | 4627 signature |
| SLH-DSA-SHAKE-256s (FIPS 205 Table 2) | 64 | 128 | 29792 signature |
| X25519MLKEM768 (RFC 10024) | 1216 | 2432 | 1120 ciphertext, then a 64-byte shared secret |

The SLH-DSA secret key is `4 * n` with `n = 32`, so 128 bytes.

FIPS 205 Table 2 prints the public key and the signature.

FIPS 204 allows a private key to be stored as the 32-byte seed.

This record stores the expanded key from Table 2.

Sign does not re-expand it, and there is not a second representation in the API.

Against the classical sizes this replaces:

ML-KEM-768's public key is 37 times an X25519 public key (1184 / 32).

ML-DSA-65's signature is 51.703125 times an Ed25519 signature (3309 / 64).

SLH-DSA-SHAKE-256s's signature is 466 times an Ed25519 signature (29792 / 64).

A sealed message is the plaintext plus 40 bytes.

The data a program pays when it holds a value is the table above.

The code a program pays when the IR names `crypto` is the measured table in [Measurements](#measurements).

Hello and words do not pay it.

They do not import the module, and their golden IR does not name a crypto symbol.

## What this path gives up

RSA, ECDSA, and Ed25519 are not available, including for a host that only speaks them.

AES-256-GCM is not available.

A stored counter for AES-GCM is not built.

Hybrid TLS as a protocol is not built.

The 64-byte concatenation is as far as interop goes.

Signatures are large.

A lockfile that records an ML-DSA-65 verifying key stores 1952 bytes of key, 3904 hex characters, on every signed entry.

SLH-DSA-SHAKE-256s signatures are 29792 bytes, paid when a release key is signed, not on each package.

The browser does not get a constant-time promise.

The details are below.

`jb-pkg` writes `blake3` and `sha3-256` on each locked package.

SPEC §12.3 still names sha-256.

This record does not edit SPEC.md.

No `junebug.lock` in this repo uses either line yet.

A seeded random generator is not in the surface.

A test cannot pin signature bytes, because `sign` is hedged.

Conformance checks that `verify` returns true.

## Options

| option | why it loses |
| --- | --- |
| classical algorithms by default, post-quantum behind an opt-in | the default is the one programs and the package manager will call. an opt-in nobody imports does not sign a release |
| hybrid on every key agreement | X25519 would be on the default path. the record keeps it behind `crypto.hybrid` |
| AES-256-GCM as the one cipher | on this host, with AES-NI, a 16-byte seal is 220.8 ns against 1070.1 ns. on wasm32-wasip1 the same call is 2585.0 ns against 447.9 ns, and a 1024-byte seal is 26060.3 ns against 3877.3 ns. the wasm file is also larger, 121544 bytes against 111643. wasm32 is a release target |
| both ciphers | two seal paths. the measurement picks one, and `seal` calls that one |
| a misuse-resistant cipher (AES-GCM-SIV) | a third construction. hiding the nonce is the misuse control this record actually implements |
| ML-KEM-512 or ML-DSA-44 in the default module | FIPS 203's own default is ML-KEM-768. category 1 is a second, weaker set |
| all twelve SLH-DSA parameter sets | the root needs one. the small category-5 set is that one |
| BLAKE3 only, or SHA-3-256 only | one digest. the signature binds both, so a checker can recompute the NIST hash without linking BLAKE3, and can recompute BLAKE3 without treating SHA-3 as the only tree hash |
| keep sha-256 in the lockfile | it is the digest §12.3 names, and it is the one this record is replacing. a third hash in the toolchain, next to SHA-3 and BLAKE3 |
| PQClean, or a C library, in the runtime | the runtime would grow a second language. the link failure would get a C fallback, which the targets ADR already refuses |
| AVX2 on x86-64 now | libcrux `simd256` compiled (`check ok simd true`) and the ML-KEM-768 times matched the portable backend. a second lowering that this host did not pay for |
| libcrux for ML-KEM and ML-DSA, RustCrypto for SLH-DSA | the verified arithmetic, and a second family in one staticlib. the wasm bundle is 519379 bytes against 171457 for RustCrypto alone. encapsulate and decapsulate were slower on both targets |
| a type named `Secret` plus `SecretBytes` | two types for one buffer |
| `.description` returns a fixed string such as `secret` | interpolation would still compile, and the program would look like it had printed the value. JB2021 refuses the operation |
| `is` on secrets, implemented in constant time | `is` is structural equality and the memoization key (§9.6, §10.6). a secret must not be a cache key. `.equals` is the other operation |

## Limits

Grover's search on a 256-bit key is on the order of 2^128 iterations.

It does not turn the key into a 128-bit key, and this record does not quote a gate count.

SHA-3-256 and BLAKE3 are 256-bit hashes.

A classical collision search is 2^128 evaluations.

A quantum collision search (Brassard, Høyer, Tapp) is on the order of 2^{256/3}, about 2^85.

The package check is the ML-DSA signature over the digest.

Widening the hash is not a substitute for that signature, and this record does not do it.

Constant time, in this record, means the linked code does not branch on secret bytes and does not use a secret byte as a memory index, and `jb_secret_eq` does not return early.

The spike checked that with stock Valgrind 3.22.0 memcheck and with a dudect loop.

There is no ctgrind-patched Valgrind on this machine.

The client requests are `VALGRIND_MAKE_MEM_UNDEFINED` and `VALGRIND_MAKE_MEM_DEFINED` from `/usr/include/valgrind/memcheck.h`.

The command is `valgrind --error-exitcode=99 --undef-value-errors=yes --leak-check=no`.

A constant-time xor accumulator over two tainted 32-byte secrets exits 0.

`slice ==` on the same pair also exits 0.

`-O2` lowered that compare to a branchless `pcmpeqb`, so memcheck's clean exit is not a proof that the compare is constant time.

dudect separates it: n=4000, Welch t=-53.447, mean 62.5 cycles when the buffers match and 67.4 when they differ at byte 0.

The accumulator's t is 5.618 with means 62.5 and 62.1, a 0.4 cycle gap on a tiny variance.

Marking a whole decapsulation key undefined makes memcheck exit 99 inside both libraries, on the release build and again after `RUSTFLAGS="-C target-cpu=x86-64 -C target-feature=-avx2,-aes"`.

The unstripped stacks name `libcrux_ml_kem::ind_cca::instantiations::portable::decapsulate` and `ml_kem::decapsulation_key::DecapsulationKey<MlKem768>::decapsulate`.

The public encapsulation key lives inside that secret-key object, so those flags are not a proof of a branch on a secret coefficient.

dudect on decapsulate, honest ciphertext against one flipped byte, does not separate: libcrux portable t=0.814 (means 78611.6 and 78478.7 cycles), RustCrypto t=-0.289 (means 32269.9 and 32345.0), n=4000.

That is the evidence this machine can produce.

It is not a proof.

It is not a property of a browser.

On `wasm32-wasip1` the `-O2` IR still has `store volatile i8 0` for a `Zeroize` array drop, and the assembly lowers those to `i32.store8`.

The wasm text has no volatile bit.

A browser JIT was not run.

It may delete a store to a buffer that is freed next, and it may keep a copy of linear memory the module cannot see.

A root key or a release key does not belong in a browser module.

Native and WASI are where those keys are used.

A browser module may `verify` and may `encapsulate`.

The running time of that verify is not a promise.

RustCrypto's ML-KEM, ML-DSA, and SLH-DSA crates say they have not been independently audited.

libcrux's portable proofs were the other side of the measurement, and this record does not link that crate.

SLH-DSA has neither a proof nor a second implementation to bind.

The root uses that algorithm because a hash-based signature is the one that does not depend on lattices.

Saying the evidence is thin is the point of naming the crate.

## Typed IR

`Ty::Bytes` and `Ty::SecretBytes` are the new types.

The key types are `Named` types with no fields the program can read.

`Op::SecretEq` is the compare.

`Op::Show` stays the description op, and it is illegal on a secret.

Crypto operations are `Call` to `jb_crypto_*`, the same shape as `jb_print`.

They are not new arithmetic ops.

```rust
enum Ty {
    // existing types stay
    Bytes,
    SecretBytes,
}

enum Op {
    // CmpEq stays illegal for SecretBytes and for secret key types
    SecretEq,
    // Show stays illegal when the operand contains a secret
}
```

A later backend reads this IR.

It does not grow a load of a secret's bytes.

## Measurements

The machine is Linux 6.12.115+ x86_64, an Intel Xeon with `aes`, `avx`, `avx2`, `sha_ni`, `sse2`, and `ssse3`, 4 cores.

rustc 1.100.1 (20ddd0171 2026-11-25), Ubuntu clang 18.1.3, llvm-objdump 18, Valgrind 3.22.0, wasmtime 29.0.1 (58282df89 2025-01-21).

The profile is opt-level 3, lto off, codegen-units 1, panic abort, strip symbols.

The zeroize IR is the same profile with `-C opt-level=2` and `--emit=llvm-ir --emit=asm`.

Native text is `size`.

Wasm file size is the stripped `.wasm` (llvm-strip-18 `-s` did not shrink it further).

Times are nanoseconds, the mean of per-call samples, with the sample standard deviation.

The rows are in `spikes/jcp-0009/evidence/results.json`.

The wasm SLH-DSA times, and the two bundle runs the first gate did not save, are in `spikes/jcp-0009/evidence/wasm-followup.txt`.

```sh
cd spikes/jcp-0009
cargo build --release
cargo build --release --target wasm32-wasip1
# each bench binary prints JSON lines. wasm:
wasmtime run -W max-wasm-stack=16777216 target/wasm32-wasip1/release/<bin>.wasm bench
cargo rustc -p leak --release -- --emit=llvm-ir --emit=asm -C opt-level=2
valgrind --error-exitcode=99 --undef-value-errors=yes --leak-check=no target/release/leak ct-eq
target/release/leak dudect
target/release/kats vectors
```

Stripped native text, then the wasm file:

| program | native text | wasm file |
| --- | --- | --- |
| hello | 320492 | 51946 |
| hello, crypto crates linked and unused | 320492 | 51946 |
| ML-KEM-768, libcrux portable | 849901 | 303153 |
| ML-KEM-768, libcrux `simd256` | 847425 |  |
| ML-KEM-768, RustCrypto | 430821 | 132397 |
| ML-DSA-65, libcrux portable | 781177 | 342633 |
| ML-DSA-65, RustCrypto | 441377 | 165531 |
| SLH-DSA-SHAKE-256s, RustCrypto | 387149 | 125016 |
| XChaCha20-Poly1305 | 383305 | 111643 |
| AES-256-GCM | 383845 | 121544 |
| bundle, libcrux ML-KEM and ML-DSA plus RustCrypto SLH-DSA and both ciphers | 1269844 | 519379 |
| bundle, RustCrypto ML-KEM, ML-DSA, SLH-DSA, and both ciphers | 522416 | 171457 |

`slh-dsa` 0.2.0 with `default-features = false` does not compile for `wasm32-wasip1`.

`pkcs8`'s `alloc` feature is off, and `BitString` is missing.

Default features compile.

The wasm sizes above are that build.

ML-KEM-768, n=400.

| op | libcrux portable | libcrux simd256 | RustCrypto |
| --- | --- | --- | --- |
| keygen, native | 19942.1 (2306.7) | 19571.0 (566.0) | 20207.4 (1263.8) |
| encapsulate, native | 17710.9 (1117.2) | 17794.5 (2728.1) | 8144.2 (130.2) |
| decapsulate, native | 18577.7 (818.9) | 18434.3 (2990.9) | 12649.0 (1047.4) |
| keygen, wasm | 45298.0 (3575.5) |  | 56914.7 (4669.9) |
| encapsulate, wasm | 52568.6 (3622.9) |  | 31868.3 (2365.5) |
| decapsulate, wasm | 63607.3 (3911.0) |  | 48017.6 (2934.7) |

ML-DSA-65, n=200.

Sign's spread is rejection sampling.

| op | libcrux portable | RustCrypto |
| --- | --- | --- |
| keygen, native | 66206.1 (18801.6) | 138023.5 (8695.7) |
| sign, native | 148158.8 (98225.2) | 111677.9 (8327.2) |
| verify, native | 61833.6 (4851.7) | 38227.0 (2775.3) |
| keygen, wasm | 183459.9 (16032.5) | 375479.9 (24316.0) |
| sign, wasm | 525540.7 (391321.0) | 322725.2 (16213.8) |
| verify, wasm | 162513.6 (9812.8) | 115215.5 (5908.2) |

libcrux simd256 on native ML-DSA-65: keygen 60273.6 (5175.3), sign 148592.4 (99054.2), verify 60394.2 (5661.3).

SLH-DSA-SHAKE-256s, RustCrypto, n=8.

| op | native | wasm32-wasip1 |
| --- | --- | --- |
| keygen | 75090857.1 (114833.5) | 205430366.8 (1659206.9) |
| sign | 897645802.5 (2059961.5) | 2452566637.9 (11120934.7) |
| verify | 1249288.2 (11115.7) | 3413857.4 (26461.2) |

The wasm run used `wasmtime run -W max-wasm-stack=16777216` and exited 0.

Known-answer tests use the NIST ACVP prompt and expected files at commit `975de31eb83d87039ec88934fdc47d8c312b892d` of `usnistgov/ACVP-Server`, under `gen-val/json-files/`.

`slh_dsa_siggen` expected results are 32595492 bytes, sha256 `71e8e0f7e4b0cfd1747314299204d9d4d50968d200a4ae873921eaa7aabeaad1`.

The runner is `spikes/jcp-0009/target/release/kats vectors`.

Pre-hash and `signatureInterface = internal` groups are skipped.

Pure external groups are what ran.

| suite | result |
| --- | --- |
| ML-KEM keyGen, libcrux and RustCrypto, sets 512, 768, 1024 | passed 75, failed 0, each library. prompt sha256 `3f9ce34f6c836c77958bad2729e837c3b213f44ac36c3065976e7acca6389523` |
| ML-KEM encapDecap, both libraries, encapsulation, decapsulation, encapsulationKeyCheck, decapsulationKeyCheck | passed 165, failed 0, each. prompt sha256 `998e22dfb12efb14ce9fdff911ca634b13612819a1806f25da69adba7e16db91` |
| ML-DSA keyGen, both, sets 44, 65, 87 | passed 75, failed 0, each. prompt sha256 `43e81ad820e495dbcad086fe27c1008393a8c32100bbbff77c558c3f06dcefef` |
| ML-DSA sigGen, pure external | passed 90, skipped 270, failed 0, each. prompt sha256 `447749d72817b211160d243311ce32302f3023e59c355b0f70be2bd3e9e7830d` |
| ML-DSA sigVer, pure external | passed 45, skipped 135, failed 0, each. prompt sha256 `e2cba4589389756fa0bea1a7e6837138bf0a81f9d14234c9ee8f6d33caa1654e` |
| SLH-DSA keyGen, RustCrypto, all 12 sets | passed 120, failed 0. prompt sha256 `bce170976f257ee3dfc8c54ea46722ccb553539847daa6d8048f0216cc28b51c` |
| SLH-DSA sigGen, pure external | passed 168, skipped 456, failed 0. prompt sha256 `afa673eacdf0aec53512a159159b7632684adfcd0d88f8640a7f6f5796aacdc8` |
| SLH-DSA sigVer, pure external | passed 168, skipped 336, failed 0. prompt sha256 `4e7beb1233e47baa0acdd36417c66c45811aa40a4e32ffdb1a35d93b13b289fb` |

C2SP CCTV ML-KEM, from `https://github.com/C2SP/CCTV` at `main`.

The tree has `modulus/`, `strcmp/`, and `unluckysample/`.

There is no `unlucky/` directory.

The README still says `unlucky/`.

| file | result |
| --- | --- |
| `modulus/ML-KEM-768.txt.gz`, 780 lines, sha256 of the gzip `22308df988866e2731c9b79bfa0ce754ea962a77b198436d56bde6481a526af7` | both libraries rejected every line. passed 780, failed 0 |
| `strcmp/ML-KEM-768.txt`, sha256 `2b09aa46d8b1c7b9a549a25f009cbd3937b98df177e868d3eb6395930079e4fa` | both libraries' decapsulation equals the published shared secret. passed 1 |
| `unluckysample/ML-KEM-768.txt`, sha256 `fede6f787581dc708e5c3337d7e49de33333d23023470668cd0588b65ad0ba90`, one record | encapsulating the published encapsulation key with the published message matches the published ciphertext and shared secret, on both libraries. key generation from the published `d` and `z` agrees between the two libraries and disagrees with the published key at byte 0. `SHA3-512(d)`'s first 32 bytes are the rho at the end of that key. the CCTV README says these vectors use a FIPS 203 draft XOF index order. ACVP key generation, which is final FIPS 203, passed. this sample is not counted as a pass |

A separate process, `kats vectors modulus-encaps`, exits 0.

RustCrypto prints `rejected`.

libcrux's `validate_public_key` is false, and `encapsulate` returns a ciphertext of 1088 bytes and a shared secret of 32 bytes.

Flipping ciphertext byte 0 and decapsulating returns a different 32-byte secret on both libraries.

Passed 2.

A decoder smoke test, not a campaign: 2000 random single-bit flips of an ML-KEM-768 ciphertext, 0 panics, 1994 decapsulations differed from the honest secret, 6 did not.

500 single-byte flips of an encapsulation key, and `validate` rejected 10 of them.

Passed 2500.

The JSON is `spikes/jcp-0009/evidence/kats.json`.

The vectors are downloaded by that spike and are not in the repo.

## Proof

This change runs the existing suite.

The cryptographic numbers are the spike above.

They are not a junebug backend.

```sh
cargo test --manifest-path tools/Cargo.toml
cargo run --manifest-path tools/Cargo.toml -p jb-conformance
cargo run --manifest-path tools/Cargo.toml -p jb-docs -- check
```

Pass: the three commands exit 0.

Hello and words goldens are unchanged.

They are the evidence that those programs do not name a crypto symbol.

`jb-rt-crypto` is linked by `jb-codegen`.

The size gate is `hello_and_words_do_not_grow_when_crypto_is_linked` in `tools/codegen/tests/execute.rs`.

A program whose IR does not name `crypto` grows by 0 bytes when the unused archive is on the link line.

The spike's LLVM excerpts for `zeroize` 1.9.2 stay in [Zeroing](#zeroing): volatile stores, or `llvm.memset` plus the empty asm barrier.

`jb_secret_eq` is the accumulator, and a `slice ==` is not that function.

## Open questions

The unnamed default is category 3.

`KemKind::default` is ML-KEM-768.

`SignerKind::default` is ML-DSA-65.

The module also names ML-KEM-1024 and ML-DSA-87.

The toolchain signs with ML-DSA-65.

The root is SLH-DSA-SHAKE-256s.

The benches and the CCTV files ran at 768 and 65.

The ACVP files ran at every set.

`crypto.hybrid` is specified as X25519 with ML-KEM-768, the X25519MLKEM768 construction in RFC 10024.

`tools/rt-crypto` does not build that module.

It does not speak TLS.

The open choice is whether that module ships in v1, or waits until there is a TLS stack to interoperate with.
