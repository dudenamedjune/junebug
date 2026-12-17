# changelog

## 2026-12-16: JCP-0028, host ABI 2.1

- host ABI 2.1, major stays 2 and minor becomes 1. a 2.1 host accepts 2.0 and 2.1 modules. a module importing `jb_schema` presents 2.1; compute modules such as hello still present 2.0.
- `jb_schema(ptr, len)`: optional import called once by a state module during `jb_entry`, before `init` and state emission. payload `[0x01, compact JSON]` with `version`, `state`, `action`, `request`, and `types` ids 0 through 63. publishes the `State` shape, the full `Action` enum, and the request type when present.
- payload actions: `jb_event` keeps the version 1 envelope `[0x01, u32le N, name]` for nullary actions and adds version 2 `[0x02, u32le N, name, u32le M, JSON]` for named action fields. missing, extra, or mistyped fields trap `action payload`; unknown action traps `unknown action`. buffer cap 65536, `len == 0` no-op, and pre-entry trap stay the same.
- `jb build ... --emit-bindings ts [--bindings-out <path>]` writes a per-program TypeScript file with `State`, `Action` with `kind`, request and effects types, and `encodeAction(action)` returning `{name, fields}`. default is beside the artifact with `.bindings.ts`. separate from the five generic `--emit-host` contracts.
- `jb_restore(ptr, len)`: optional state-module export. input is the `jb_state` snapshot bytes `[0x01, compact JSON of State]`. replaces retained state and emits fresh `jb_state` (and `jb_effects` when present) before returning. traps `restore before entry`, `restore too long`, `restore layout`, and `state type`.
- effects: optional pure `to request(state: S) gives List of (Effect of Reply)`. after each `jb_state` the runtime calls optional import `jb_effects(ptr, len)` with `[0x01, compact JSON]` of the request list. the host compares lists by structural equality, performs new effects through its capability bag or adapter world, and sends `hearing(receipt)` through event v2 if the effect is still in the latest request list. operations `get(url)`, `wait(millis)`, `save(key, value)`, `load(key)`; success `ok(reply, value)`, failure `failed(reply, detail)`. `Action` must contain `hearing(receipt: Receipt of Reply)`. no network capability added to 0.3.0.
- no grammar change, no token-cost change, language version stays 0.3.0.

## 2026-12-16: JCP-0027, presentation stays in the adapter

- junebug stays a domain language: `State`, `Action`, `init`, and `update`.
- adapters own presentation (React, SwiftUI, HTML/CSS, Compose) and read `State` and send `Action`.
- no view language, view schema, or host ABI change in 0.3.0. a view language may come later as a layer beside junebug.
- JCP-0012 stands: `Node`, `jb_paint`, `jbScreenInit`, and `jbScreenOn` stay out.

0.1.2 was approved on 2026-12-09 (SPEC §16.1). 0.3.0 folds JCP-0005 through JCP-0010. JCP-0012 retires `std.ui` inside that document and moves the host ABI to 2.0. further changes go through numbered JCP proposals only.

## 2026-12-13: JCP-0012, host ABI 2.0

- `std.ui` is retired. `Role`, `Axis`, `Row`, and `Node` are not built in. `jb_paint` is gone.
- a state module has no `main`. it defines `init` and `update(state, action) gives` the same state. an English screen lowers to `State`, `Action`, `init`, and `update`.
- `jb_state` sends that value. byte 0 is `0x01`. the rest is compact UTF-8 JSON. the host copies it before the call returns.
- `jb_event` keeps the 1.1 envelope, the 65536-byte buffer, the pre-entry trap, `memmove`, and the no-truncation traps.
- hello, words, and `pq` do not import `jb_state` and do not export `jb_event`.
- linking an unused crypto archive must not grow hello or words. a rust staticlib may satisfy compiler-rt builtins and shrink a wasm module. the crypto names stay out of the binary.

## 0.3.0, 2026-12-12: JCP-0005 through JCP-0010 folded in

- `Role.code` (JCP-0011). a text node may say the text is source. `Node.button` is unchanged.

june's locked word calls and category 3 defaults, recorded in `changes/JCP-0010.md` and `changes/JCP-0009.md`.

- controlled English is the source language for a new file. the first word picks one of 21 sentence patterns. a period ends a leaf sentence. a colon opens a block. `a whole number` is `Int`. `Say` prints. `followed by` joins text.
- a sentence lowers to the 0.2.0 tree. a file whose first code word is lowercase still parses. examples 01 through 06 use the new sentences. examples 07 through 10 stay as they were.
- a misspelled sentence gets one deterministic hint. the hint is a closed synonym table, then Levenshtein distance at most 2. a name uses distance at most 1. no model is called.
- the parser emits four highlight classes: `stem`, `value`, `action`, `unrecognized`.
- `Int.min` is the minimum `Int`. an integer token that does not fit is JB0004. unary minus of `9223372036854775808` fixes to `Int.min`.
- float `.description` is `inf`, `-inf`, `nan`, `-0.0`, `0.0`, or the shortest decimal with a point. bool `.description` is `true` or `false`.
- a panic is one json object on stderr and exit 70.
- the adapter boundary is `jb_paint` and `jb_event`.
- secret defaults are `ML-KEM-768` and `ML-DSA-65`. the cipher is `XChaCha20-Poly1305`. `SigningKey`, `DecapsulationKey`, and `SecretBytes` have no text conversion. `Say the release key.` is JB2021. a quoted secret literal is JB4101. a vault load is a branded host handle.
- `jb-rt-crypto` (`tools/rt-crypto`) is the post-quantum static library. `jb-codegen` links it only when the LLVM text names `jb_rt_crypto_prove` or `jb_crypto_`. hello and words do not. passing the unused archive does not change their size (0 bytes) on linux native, WASI, and the browser module (`tools/codegen/tests/execute.rs`).
- runtime defaults, from `tools/rt-crypto/src/lib.rs` and `tools/rt-crypto/src/kinds.rs`: KEM `ML-KEM-768` (also `ML-KEM-1024`), signature `ML-DSA-65` (also `ML-DSA-87`), root `SLH-DSA-SHAKE-256s`, cipher `XChaCha20-Poly1305`, hashes `BLAKE3`, `SHA-3-256`, `SHAKE256`, and `HKDF-SHA3-256`. `crypto.hybrid` (X25519 with ML-KEM-768) is specified and not built.
- `jb-pkg` resolves a package, writes `junebug.lock` version 1 with `blake3` and `sha3-256`, and signs that pair with `ML-DSA-65`. an offline `SLH-DSA-SHAKE-256s` root signs the release verifying key and revocations. the root does not sign packages. install and build script keys are rejected with JB4003 (`tools/pkg/src/manifest.rs`). SPEC §12.3 already forbids an install script. SPEC §11.5 still defines JB4003 as unknown module. numbering the script ban as JB4003 in SPEC §12.4 will be proposed. the approved spec was not edited for it.
- `jb-fmt` lays out v0.3 controlled English. v0.2 source that still parses is reprinted through `jb-check`.
- `jb-lsp` speaks the language server protocol on stdin and stdout. diagnostics, quick fixes, semantic tokens, and formatting come from `jb-fmt`.
- `editors/cursor` is a local Cursor extension for `.jb` files (version 0.3.0). it is not published. it launches `jb-lsp` and formats on save with `jb-fmt`.
- `jb-codegen` lowers typed IR to LLVM text and asks clang to link it with `tools/codegen/rt/rt.c`. targets: linux `x86_64-pc-linux-gnu`, WASI `wasm32-wasip1` (run with `wasmtime`), and a browser module `wasm32-unknown-unknown`. a program that does not call `crypto` does not link `jb-rt-crypto`.
- `jb` is the unified command (`tools/cli`, version 0.3.0): `check [--json]`, `fmt [--check]`, `build --target native|wasi|browser` with `--emit-host ts|c|py|swift|kt`, `pkg`, and `lsp`. the five emitters write one ABI v1 contract (`junebug-host.d.ts`, `junebug-host.h`, `junebug_host.py`, `JunebugHost.swift`, `JunebugHost.kt`).
- `hosts/` holds the reference harnesses. `hosts/web/verify.mjs` runs the browser module in Node and, when Chrome is installed, in headless Chrome. `hosts/c/verify.sh` links a native linux host. `hosts/python/verify.py` calls `jb_entry` through ctypes. `hosts/verify-all.sh` runs all three. macos, windows, ios, and android are not yet verified on target hardware.
- `scripts/release/bundle.sh` writes a local `dist/junebug-<version>-<target>.tar.gz` and `SHA256SUMS` (binaries, the Cursor vsix, `manifest.json`). `--sign` signs the manifest with `jb-pkg` and leaves the signature beside the archive. `scripts/release/install-local.sh` checks the sum and copies binaries to `${PREFIX:-$HOME/.local/bin}`. `scripts/release/test-release.sh` checks that pair. none of them upload.

## 0.2.0, 2026-12-11: JCP-0001 through JCP-0004 folded in

june's decisions, recorded in `changes/JCP-0004.md`.

- the release path is native code through llvm, and wasm. react is an optional view adapter at the boundary (§2.6, §14.8). JCP-0001's typescript-to-react primary path is superseded. cranelift did not run.
- `is` and `is not` are strict structural equality. `1 is 1.0` is JB2003. `and`, `or` and `not` take `Bool` only (JB2016). `and` skips its right operand on `false`. `or` skips on `true`. `or else` handles `nothing` and failures.
- float `+ - * /` and unary `-` follow ieee 754 and do not panic. ordered compares with nan are false. `-0.0 < 0.0` is false. float `mod` truncates toward zero. a `Map` or `Set` key that contains a `Float` is JB2017.
- `Map` and `Set` equality ignores order. iteration is insertion order. the memoization key is `is` plus that order (§10.1, §10.6).
- the minimum `Int` divided by `-1` panics (JB5001). the minimum `Int` modulo `-1` is `0`. `mod` by `0` panics (JB5003).
- payload-less enums order by declaration order, first declared lowest. `try` on a non-or value is JB2018. `or else` on a non-or left operand is JB2019. an `or else` with no result type is JB2020. JB2007 stays the enclosing `gives`.
- `std.ui` (§14.6) and `std.effect` (§14.7) use the JCP-0002 names. a function that gives `Node` or `Node of A` is a pure position (JB2011). phrase grammar is not in `grammar/*.ebnf`.
- not added: bitwise operators, shifts, power, unsigned integers, `xor`, `implies`. `hinting` stays as it was. nested patterns stay deferred (§17 q8). concurrency stays open. the effect half of q9 is `Effect` values.
- language version in `junebug.toml` is `"0.2"`.
- the operator rules are checked by `tools/checker` (`conformance/ops/`).

## 0.1.2, 2026-12-09: approved by June Lara. Frozen baseline; further changes go through JCP-NNNN proposals.
june's decision on q15: yes.
- shadowing is a core compile error, **JB2012** (the code that meant "same-block rebinding", widened). a name is bound once per function across `let`, parameters, `for each` variables, lambda parameters and match binders. scopes that don't enclose each other (two `if` branches, two `match` arms, two lambdas side by side) may reuse a name (§9.2).
- every JB2012 finding carries a rename fix: span edits that rename the later binding and the uses that refer to it to a fresh name (`total2`).
- `june.no-outer-mutation` is now a `[[native]]` belief. june's must-rules are now two: `june.no-nested-if`, `june.derive-dont-store`. the team lock has 6 effective rules (was 7).
- `examples/violations/outer-mutation.*` → `shadowing.*`. new tests in `conformance/shadow/`. prototype check in `tools/shadow.py`.
- q15 marked resolved in §17.3. new q21: may sibling scopes reuse a name? (recommend yes).

## 0.1.1-draft, 2026-12-09
june's feedback: the spec showed no react, redux or typescript influence. then a scope change: cut projectional editing.

react, redux, typescript (decision table: SPEC §3.2, from the primary docs, read 2026-12-09)
- purity is a contract (§9.7). new core error JB2011: an effect in a lambda, a derived `let` or a top-level `let`. prototype-built (`tools/check.py`, `conformance/core/`).
- memoization contract, §10.6: any pure call may be cached, keyed by structural equality, with no bail-outs.
- `std.store` (§14.5, `examples/09-store/`): one state, changed only by actions through a pure `update`, derived `state` and `history`, `send` and `rewound` for time travel. needs the built-in protocol `Plain` (§8.4) and `List.take` (§14.3).
- nominal declared types, structural function types (§8.10).
- enums as discriminated unions (§8.3.1). a missing-case error lists the arms and offers them as a fix (§9.5).
- narrowing of `T or nothing` by `is nothing` and `is not nothing` on names and member paths (§8.11, `examples/10-narrowing/`).
- `List.description` prints as `[a, b]` (§8.4).
- §13.9 core or profile, from the rules of hooks.
- rejected, with reasons in §3.2: hooks as state, `memo`/`useMemo`, jsx, keys and reconciliation (for now), middleware, immer, structural typing of declared types, `satisfies`, literal types, general unions, `?.`.

scope change: one syntax, one formatter
- removed the views concept, the agent view and its grammar, `.jba` files, `.jbt.json` tree storage, the view/printer round-trip contract, node paths and keys in diagnostics, and the personal `[view]` half of profiles.
- the `.jb` text is the program. the formatter (§7) has a four-part contract: canonical, idempotent, comment-preserving, tree-preserving. `tools/fmt_check.py` checks it.
- §1.2 states june's two ranked goals: reads like a book, then optimized for an ai agent (low tokens, one way to say each thing, machine-actionable diagnostics, few retries).
- foreign spellings (`==`, `&&`, `const`, `class`, …) are recognized with a hint, and operators carry a span edit (§7.4, JB0002, JB1005). diagnostics gain span edits, and a rule that tools report every finding in one run (§11.4).
- tried the old agent syntax's cheap spellings one at a time on the english layout (§2.5, §17.2). none saves 1%, so english spellings stand. the savings were layout and `let`.
- token table is now junebug, typescript, swift. on the 12-file corpus junebug is 20% under typescript and 14% under swift. on the 0.1.0 corpus (01–08) it is 1656 / 2032 / 1955, unchanged.
- q15 (shadowing) re-evaluated: recommend a core error. new questions q5 (tab indent), q13 (`?.`), q16–q20.
- files: `grammar/english.ebnf` → `grammar/syntax.ebnf`. `tools/views.py` → `tools/syntax.py`. removed `tools/roundtrip.py`, `tools/keys.py`, every `.jba` and `.jbt.json`.
- READABILITY-STUDY.md is now two forms (junebug, typescript) with a design-only agent arm (§9).

## 0.1.0-draft, 2026-12-09
- first draft. lang-spec scrap discarded.
- stdlib: `has` → `contains` on Map and Set, and `test` parameters → `check` (`has` and `test` are keywords).
- added q15 (agent view makes shadowing look like mutation), found while building the readability study.
