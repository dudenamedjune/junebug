# Post-quantum

spec: 0.2.0

sources: SPEC.md §8.4, §9.6, §9.7, §10.2, §10.6, §12.3, §12.4, §14, tools/ir/src/ir.rs, tools/ir/src/verify.rs, tools/ir/tests/golden/01-hello.ir, changes/JCP-0009.md

- [SPEC.md](../../SPEC.md)
- [Targets](0001-targets.md)
- [JCP-0009](../../changes/JCP-0009.md)

This record decides the cryptographic surface.

It does not change SPEC.md.

It does not change the grammar.

No cipher is linked here.

A byte count for a key or a signature is the size from the standard.

A byte count for a compiled module is not, because `jb-rt-crypto` does not exist yet.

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
| ML-KEM-768 | FIPS 203 | key encapsulation, the default |
| ML-KEM-1024 | FIPS 203 | key encapsulation, category 5 |
| ML-DSA-65 | FIPS 204 | signatures, including packages and releases |
| ML-DSA-87 | FIPS 204 | signatures, category 5 |
| SLH-DSA-SHAKE-256s | FIPS 205 | the root that signs release keys |

ML-KEM-512, ML-DSA-44, and the other eleven SLH-DSA parameter sets are not names in the module.

FIPS 203 recommends ML-KEM-768 as the default.

The fast SLH-DSA sets exist to sign often.

The root signs a release key rarely, so the small signature set is the one that is named.

The one authenticated cipher is XChaCha20-Poly1305.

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

Confidentiality and the tag both fail.

This is not a construction that survives nonce reuse.

AES-GCM-SIV would be that construction, and it is not in this surface.

What the long nonce decides is a narrower question.

The runtime draws the nonce at random, because a stored counter needs a place to live across processes, and junebug has no such place.

SP 800-38D caps one key at 2^32 messages when the 12-byte nonce is chosen at random.

A 24-byte nonce does not have that cap for any number of messages this runtime will seal.

wasm32 has no AES instruction.

ChaCha20 is a software cipher on that target.

AES-256-GCM would be a second implementation, with a shorter nonce, for hosts that already speak AES-GCM.

Those hosts are the same kind of interop as X25519, and this record does not add a second opt-in for them.

One cipher.

## Hybrid

`use crypto.hybrid` is the opt-in.

The default module does not export it.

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

The drop is the one unsafe block, in the runtime crate, and it is the `zeroize` crate's volatile write rather than a loop this project invents.

The LLVM that drop must lower to is a volatile memset:

```llvm
call void @llvm.memset.p0.i64(ptr %p, i8 0, i64 %n, i1 true)
```

The last argument is `isvolatile`.

Dead-store elimination does not remove a volatile store.

A plain store of zeros is not acceptable.

At `-O2`, a store whose address does not escape is a dead store, and a secret that dies at the end of `main` is that store.

Link-time optimization does not change the requirement.

The volatile flag is what keeps the stores.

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

It is a property of the link line.

It is not a measured delta, because the crypto library has not been built.

Inside `jb-rt-crypto` the link is one library.

A program that only hashes still links ML-DSA and SLH-DSA.

Splitting the library per algorithm waits until someone measures the wasm.

Three libraries before a measurement is a second design.

## Which code is bound

The runtime binds crates.

It does not implement these algorithms.

| job | crate | what is known about it |
| --- | --- | --- |
| ML-KEM | `libcrux-ml-kem`, portable backend | portable field arithmetic, NTT, serialization, and the high-level algorithm are verified with hax and F\*. This is not a third-party audit. The Neon backend is not verified, and it is not linked |
| ML-DSA | `libcrux-ml-dsa`, portable backend | the project verifies its arithmetic, NTT, and serialization the same way. Same limit: not a third-party audit |
| SLH-DSA | RustCrypto `slh-dsa` | no proof and no independent audit. libcrux does not ship SLH-DSA. The root's algorithm is the one with the weakest evidence |
| XChaCha20-Poly1305 | RustCrypto `chacha20poly1305` | the secret-dependent paths are bitwise |
| SHA-3, SHAKE, HKDF | RustCrypto `sha3` and `hkdf` | HKDF-SHA3-256 is HMAC-SHA3-256 |
| BLAKE3 | the `blake3` crate | 32-byte output |
| random | `getrandom` on the host; WASI `random_get` on `wasm32-wasip1`; import `jb_random` on `wasm32-unknown-unknown` | the browser loader fills `jb_random` from `crypto.getRandomValues` |

PQClean is not linked.

It is C, and a second language in the runtime is a second runtime.

The portable backend is what every triple links, including x86-64.

AVX2 is faster where the proofs cover it, and it is a second lowering.

A later record can turn it on after a measurement, the same way Cranelift stayed off in the targets ADR.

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

`open` of a bad tag is `CryptoError.rejected`, and it does not return plaintext.

`verify` of a bad signature, including a wrong length, is `false`.

FIPS 204 requires that length check.

It is not a panic.

## Supply chain

`junebug.lock` today records a sha-256 of each dependency's canonical trees (§12.3).

This record changes that digest to BLAKE3, 32 bytes, written as 64 hex characters.

The trust in the digest is the signature over those 32 bytes, not the hash family.

SHA-3-256 stays in `crypto` for programs and for HKDF.

It is not a second digest in the lockfile.

Each lock entry carries an ML-DSA-65 signature of the raw BLAKE3 bytes, the signer's ML-DSA-65 verifying key, and the SLH-DSA-SHAKE-256s signature of that verifying key.

The root verifying key is 64 bytes at `tools/trust/root.slh`.

That file is not in this change.

No root key has been generated.

A compiler release is a BLAKE3 of the artifact, an ML-DSA-65 signature, and the same chain back to the same root.

Packages, lockfiles, and compiler releases use one signature algorithm.

ML-DSA-87 stays available to programs.

The toolchain does not use it.

The root is the category-5 key, and it is hash-based so a break in the lattice schemes is answered by signing a new release key.

The root changes only by a change to the file in the repo.

A signature that does not verify is JB4006.

The message names the file.

There is no registry in 0.2.0 (§2.2), and this record does not add one.

Path dependencies are signed the same way once the package manager exists.

This repo has no `junebug.lock` today, so nothing in the tree fails the new check.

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

The wasm cost of importing `crypto` is the `jb-rt-crypto` staticlib plus, on `wasm32-unknown-unknown`, the `jb_random` import.

That code size is unmeasured.

The data a program pays when it holds a value is the table above.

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

SHA-256 stops being the lockfile digest when this is folded.

No lockfile in this repo uses it yet.

A seeded random generator is not in the surface.

A test cannot pin signature bytes, because `sign` is hedged.

Conformance checks that `verify` returns true.

## Options

| option | why it loses |
| --- | --- |
| classical algorithms by default, post-quantum behind an opt-in | the default is the one programs and the package manager will call. an opt-in nobody imports does not sign a release |
| hybrid on every key agreement | X25519 would be on the default path. the record keeps it behind `crypto.hybrid` |
| AES-256-GCM as the one cipher | SP 800-38D caps a random 12-byte nonce at 2^32 messages per key, and wasm32 has no AES instruction. a stored counter is state the language does not have |
| both ciphers | two seal paths. one of them has to be the one `seal` calls |
| a misuse-resistant cipher (AES-GCM-SIV) | a third construction. hiding the nonce is the misuse control this record actually implements |
| ML-KEM-512 or ML-DSA-44 in the default module | FIPS 203's own default is ML-KEM-768. category 1 is a second, weaker set |
| all twelve SLH-DSA parameter sets | the root needs one. the small category-5 set is that one |
| SHA-3-256 as the lockfile digest, beside BLAKE3 | two digests of the same trees. the signature is the check. BLAKE3 is the fast hash of a tree |
| keep sha-256 in the lockfile | it is the digest §12.3 names, and it is the one this record is replacing. a third hash in the toolchain, next to SHA-3 and BLAKE3 |
| PQClean, or a C library, in the runtime | the runtime would grow a second language. the link failure would get a C fallback, which the targets ADR already refuses |
| AVX2 on x86-64 now | a second lowering before a measurement. the portable backend is the one with the proofs, and wasm can link it |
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

That is a property of the source that is linked and of the LLVM we require for the zeroing store.

It is not a property of a browser.

Wasm has no volatile.

clang lowers the volatile memset to ordinary stores.

The browser's compiler may delete a store to a buffer that is freed next, and it may keep a copy of linear memory the module cannot see.

A root key or a release key does not belong in a browser module.

Native and WASI are where those keys are used.

A browser module may `verify` and may `encapsulate`.

The running time of that verify is not a promise.

libcrux's proofs are not an audit, and they do not cover every function in the crate.

SLH-DSA has neither a proof nor an audit.

The root uses that algorithm because a hash-based signature is the one that does not depend on lattices, and because no verified implementation is what this record can bind.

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

## Proof

This change runs the existing suite.

It does not claim a crypto implementation.

```sh
cargo test --manifest-path tools/Cargo.toml
cargo run --manifest-path tools/Cargo.toml -p jb-conformance
cargo run --manifest-path tools/Cargo.toml -p jb-docs -- check
```

Pass: the three commands exit 0.

Hello and words goldens are unchanged.

They are the evidence that those programs do not name a crypto symbol.

When `jb-rt-crypto` exists, the further gate is:

the link line of `examples/01-hello` and `examples/06-words` does not contain `jb-rt-crypto`.

the LLVM of `jb_secret_zero` contains a volatile memset.

`jb_secret_eq` contains no early return on a data byte.

those checks are not in this change.

## Open questions

XChaCha20-Poly1305 is the cipher because the nonce is random and 24 bytes do not collide.

Confirm that, or say the one cipher should be AES-256-GCM and accept a counter.

BLAKE3 is the lockfile digest.

SHA-3-256 stays the HKDF hash.

Confirm that split, or say the lockfile should stay on a NIST hash.

`tools/trust/root.slh` does not exist.

Signatures cannot be checked until those 64 bytes are real.

Say whether that file is part of folding JCP-0009, or a later change.

One `jb-rt-crypto` means a program that only hashes links SLH-DSA.

Confirm that the split waits on a wasm measurement.

The buffer type is `SecretBytes`.

A type named `Secret` is not added.

Say if that name should exist beside it.
