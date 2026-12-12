# Junebug host ABI v1 freeze

Frozen on 2026-12-12.

The constants live in `tools/codegen/src/host.rs` as `HOST_ABI_MAJOR = 1` and `HOST_ABI_MINOR = 0`. Every host emitter prints them as `JB_HOST_ABI_MAJOR` and `JB_HOST_ABI_MINOR`. C, TypeScript, Python, Swift, and Kotlin describe the same functions and the same version. This document records that contract. A change to the contract is a new freeze.

`jb build --emit-host ts|c|py|swift|kt` writes the contract next to the artifact, or at `--host-out`. The Swift file is `JunebugHost.swift`. The Kotlin file is `JunebugHost.kt`.

## Version constants

| Name | Value | Meaning |
|---|---|---|
| `JB_HOST_ABI_MAJOR` | 1 | Incompatible generation. A host accepts only this major. |
| `JB_HOST_ABI_MINOR` | 0 | Compatible revision within major 1. A host accepts a minor less than or equal to its own. |

## Handshake

```text
reject when major != JB_HOST_ABI_MAJOR or minor > JB_HOST_ABI_MINOR
accept otherwise
```

The host passes the major and minor it is about to call. The native object does not export a version symbol. The web loader may read a `junebug-abi` custom section, or infer major 1 from the import and export shape, and then apply the same predicate.

Call the handshake before the first import or export. A rejected handshake stops the host. The host does not call `jb_entry`.

| Binding | Function | On reject |
|---|---|---|
| C | `jb_host_abi_check` returns `int` | Nonzero. The header says stop. |
| TypeScript | `jb_host_abi_check` | Throws. |
| Python | `jb_host_abi_check` | Raises `JunebugAbiError`. |
| Swift | `jb_host_abi_check` | Throws `JunebugAbiError`. `JunebugHostBox.init` checks before it stores the host. |
| Kotlin | `jb_host_abi_check` | Throws `JunebugAbiException`. `JunebugJni.attach` checks before it stores the host. |

Major 2 is rejected. Minor 1 is rejected by a 1.0 contract. Minor 0 with major 1 is accepted.

## Symbols

The host implements imports. The module implements exports. Lengths are `int32`. Pointers are host pointers on a native target and indexes into the exported linear memory on wasm32.

Required imports:

| Symbol | Signature | Contract |
|---|---|---|
| `jb_print` | `(const uint8_t *bytes, int32_t len) -> void` | UTF-8 text, including the trailing newline. |
| `jb_panic` | `(const uint8_t *bytes, int32_t len) -> void` | One JSON panic line, including the trailing newline. |

Optional imports, present only when the program references them:

| Symbol | Signature | Contract |
|---|---|---|
| `jb_paint` | `(const uint8_t *bytes, int32_t len) -> void` | Byte 0 is layout version 1. The rest is the node's description. |
| `jb_random` | `(uint8_t *bytes, int32_t len) -> int32` | Fill `len` bytes at `bytes`. Return 0, or nonzero when the host has no bytes. |

Required exports:

| Symbol | Signature | Contract |
|---|---|---|
| `jb_entry` | `() -> int32` | 0 on success. 1 when main returns a failure. A panic does not return. |
| `jb_fail_ptr` | `() -> const uint8_t *` | Failure text when `jb_entry` returns 1. |
| `jb_fail_len` | `() -> int32` | Length of that text. |
| `jb_halt_code_get` | `() -> int32` | 70 after a panic. 71 after an internal runtime fault. |

Optional export, present only when the program lowers an event:

| Symbol | Signature | Contract |
|---|---|---|
| `jb_event` | `(const uint8_t *bytes, int32_t len) -> void` | The host calls this. The module copies what it keeps. |

A wasm32 module also exports `memory`. The browser target has no WASI imports. The `jb` namespace is the wasm import module.

The emitted Swift and Kotlin files declare the optional symbols even when a given program does not reference them. That is a link hazard for Swift. See Known gaps.

## Memory, strings, and bytes

A pointer and length are borrowed for the duration of the call.

- `jb_print` and `jb_panic`. The bytes are UTF-8. The trailing newline is part of the length. A null pointer or a length less than or equal to zero is empty. The host copies the bytes if it keeps them after the call returns.
- `jb_paint`. Byte 0 is layout version 1. The host copies the buffer if it keeps the paint.
- `jb_random`. The module owns the buffer. The host writes exactly `len` bytes into it and returns 0. A nonzero return means the host wrote nothing.
- `jb_event`. The host owns the buffer it passes. The module copies any bytes it keeps before `jb_event` returns.
- `jb_fail_ptr` and `jb_fail_len`. When `jb_entry` returns 1, they describe the failure text. The module owns that memory. The host copies it before the next call into the module.

On the hosted native runtime, program text is written with `fwrite` to stdout, and a panic line is written to stderr. On `wasm32-unknown-unknown`, the same text is passed to `jb_print` and `jb_panic`. Both are the program's output.

## Capability bag

The host injects capabilities. The module does not open them itself.

| Bag slot | Import | When |
|---|---|---|
| `log.print` | `jb_print` | Always. |
| `log.panic` | `jb_panic` | Always. |
| `ui.paint` | `jb_paint` | The program paints. |
| `random.fill` | `jb_random` | The program uses crypto. `fill` writes bytes into the guest buffer and returns 0. |

Injection points:

- Web. `hosts/web/host.mjs` rejects a mismatched major before `WebAssembly.Module`, then mounts the bag as the `jb` import object.
- Swift. `JunebugHostBox` stores a `JunebugHost` only after `jb_host_abi_check` returns. `@_cdecl` imports forward to that object.
- Kotlin. `JunebugJni.attach` stores a `JunebugHost` only after `jb_host_abi_check` returns. The import methods forward to that object.
- C. The host defines the import symbols at link time and calls `jb_host_abi_check` before `jb_entry`.
- Python. `bind_native` and `load_wasm` call `jb_host_abi_check` before they use the library or instantiate the module.

Vault secrets are not a bag slot. `SigningKey`, `DecapsulationKey`, and `SecretBytes` cross the boundary as handles. The secret bytes stay in the host.

| C handle | Swift | Kotlin |
|---|---|---|
| `jb_signing_key_handle` | `SigningKeyHandle` | `SigningKeyHandle` |
| `jb_decapsulation_key_handle` | `DecapsulationKeyHandle` | `DecapsulationKeyHandle` |
| `jb_secret_bytes_handle` | `SecretBytesHandle` | `SecretBytesHandle` |

## Errors and traps

| Result | Meaning |
|---|---|
| `jb_entry` returns 0 | Success. Halt code stays 0. |
| `jb_entry` returns 1 | Main produced a failure. Read `jb_fail_ptr` and `jb_fail_len`, then copy. |
| Halt code 70 | Panic. The panic line is one JSON object and a trailing newline. On the wasm host path the module calls `jb_panic`. On the hosted native runtime the process then exits 70. |
| Halt code 71 | Internal runtime fault. On the hosted native runtime the process exits 71. |

A panic does not return from `jb_entry`.

## Compatibility

A contract `(M, N)` accepts a module that presents `(M, n)` when `n <= N`. Every other pair is rejected.

A minor bump raises `JB_HOST_ABI_MINOR` and may:

- add an optional import
- add an optional export
- add an optional capability-bag key
- add a host-side helper that a 1.0 module does not call

A minor bump keeps every existing symbol name, C type, return code, pointer meaning, `int32` length, UTF-8 rule, trailing-newline rule, and ownership rule. A 1.0 host still runs a module that presents minor 0. A module that presents a newer minor is rejected by an older contract, because that module needs the new revision.

A major bump raises `JB_HOST_ABI_MAJOR`. It is required when any of these happen:

- a symbol is removed, renamed, or given a different type
- an optional symbol becomes required
- a pointer stops meaning a host pointer on native or a wasm32 memory index, or a length stops being `int32`
- the status codes 0, 1, 70, or 71 change meaning
- print or panic text stops being UTF-8, or drops the trailing newline
- the owner of a buffer changes
- a vault handle starts carrying secret bytes across the boundary

Hosts refuse the new major before the first call into the module.

## Verified platforms

Run on this VM: Linux x86_64, Ubuntu 24.04.5 LTS, kernel 6.12.115+. `jb` 0.3.0, built with rustc 1.100.1. Objects compiled with Ubuntu clang 18.1.3 (`cc`).

Proven on a real runner means a harness executed a junebug artifact on that runner and checked the output during this freeze.

| Runner | Result on this VM |
|---|---|
| Linux native | Proven. `jb build --target native` for `examples/01-hello` and `examples/06-words` matched `expected.txt` (13 bytes and 32 bytes). |
| C99, Linux | Proven. `sh hosts/c/verify.sh`. Hello matched 13 bytes. `tools/codegen/proof/pq.jb` printed `pq ok`. |
| Python 3, Linux | Proven. `python3 hosts/python/verify.py` with Python 3.12.3. Hello status 0, 13 bytes. |
| Node and headless Chrome | Proven. `node hosts/web/verify.mjs` with Node v22.24.0 and Google Chrome 157.0.8103.50. Node and Chrome ran hello, counter, and `pq.jb`. Chrome hello was 13 bytes. ABI major 2 was rejected before instantiation. |
| Swift on Linux | Proven. `sh hosts/swift/verify.sh` with Swift 6.4.3 (`swift-6.4.3-RELEASE`, `x86_64-unknown-linux-gnu`). Hello and words matched. The `--reject-only` probe accepted 1.0, rejected major 2 and minor 1, and wrote no stdout. |
| Kotlin/JVM on Linux | Proven. `sh hosts/kotlin/verify.sh` with kotlinc-jvm 2.5.0 and OpenJDK 21.0.13. Hello and words matched. The same rejection probe wrote no stdout. |
| WASI (`wasmtime`) | Not run here. This VM has no `wasmtime` and no `wasm32-wasip1-clang`. The in-tree gate is `wasm_hello_and_words` in `tools/codegen/tests/execute.rs`. |
| macOS | Not run on macOS hardware. The Swift binding is emitted. Execution on macOS is still open. |
| Windows | Not run on Windows hardware. Bindings are emitted. Execution on Windows is still open. |
| iOS | Not run on iOS hardware. The Swift binding is the intended host. Execution on device is still open. |
| Android | Not run on Android hardware. The Kotlin/JNI binding is the intended host. Execution on device is still open. |

## Known gaps

These are defects in the current emitter or native runtime. This freeze does not change them. The Swift and Kotlin harnesses work around the ones that block hello and words, and record the rest.

1. Emitted Swift always references `jb_event` from `JunebugModule.send`. Linking a module that does not export `jb_event` fails with `undefined reference to 'jb_event'`. `hosts/swift/event_stub.c` supplies a weak definition. Detail: `hosts/swift/BUGS.md`.
2. Emitted Kotlin `jb_random` fills a copy and returns only the status code, so entropy does not land in the caller's buffer when `copy` allocates. Hello and words do not call it. Detail: `hosts/kotlin/BUGS.md`.
3. The native runtime in `tools/codegen/rt/rt.c` defines `jb_fail_ptr` as `int32_t` and truncates the address. The contract type is `const uint8_t *`. On the failure path, `jb_entry` writes the text to stderr, frees the arena in `jb_rt_shutdown`, and then returns 1, so the saved pointer does not address live bytes after the return. Hosts that need the failure text on today's native runtime read that stderr line. The Swift and Kotlin hello runs return 0 and do not read the pointer.
