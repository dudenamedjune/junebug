# junebug v0.3.0 (2026-12-12)

one syntax: the `.jb` text is the program. one formatter. goals, ranked: it reads like a book, then an ai agent can move quickly in it (SPEC §1.2). the release path is native code through llvm, and wasm. a host owns presentation (SPEC §2.6, §14.8). the host ABI is 2.1 (`docs/abi/v1-freeze.md`).

this tree is spec 0.3.0, commit `9001c14`. `jb --version` prints `0.3.0`. the crates `jb`, `jb-fmt`, and `jb-lsp` are 0.3.0. `jb-codegen`, `jb-pkg`, and `jb-rt-crypto` still say 0.2.0 in their `Cargo.toml`.

verified runs: linux native (`x86_64-pc-linux-gnu`), WASI (`wasm32-wasip1` under `wasmtime`), and headless Chrome for the browser module (`wasm32-unknown-unknown`). `hosts/web/verify.mjs` skips Chrome when the binary is absent and still runs the Node path. macos, windows, ios, and android are not yet verified on target hardware. the swift and kotlin files are ABI contracts.

| file | what |
|---|---|
| SPEC.md | the spec, v0.3.0. generated: edit `spec/SPEC.src.md`, then run `tools/build_spec.py`. an approved spec is not edited in place |
| CHANGELOG.md | what changed in each draft |
| june.junebug-profile | june's belief profile (team-shareable rules) |
| grammar/ | `syntax.ebnf` and `lexical.ebnf`. SPEC.md embeds them verbatim |
| examples/ | ten worked programs (`.jb`, `.ts`, `.swift`, `expected.txt`), violations, and a team setup |
| experiments/ | `tokens.py` writes `RESULTS.md` and `results.json` |
| READABILITY-STUDY.md, study/ | study protocol (not run) and built materials |
| CONFORMANCE.md, conformance/ | section-to-test map, negative and core tests, last run |
| tools/checker | the parser and type checker (`jb-check`) |
| tools/cli | the `jb` command |
| tools/codegen | LLVM codegen, the five ABI 2.1 host emitters, and per-program TypeScript bindings |
| tools/fmt, tools/lsp | formatter and language server |
| tools/pkg | package manager (`jb-pkg`) |
| tools/rt-crypto | post-quantum runtime (`jb-rt-crypto`), linked only when a program calls `crypto` |
| tools/ | also the python grammar check, spec build, conformance harness, and doc generator |
| docs/ | generated reference, language map, and guides. pages stamp `spec: 0.2.0` because `jb-docs -- check` requires that stamp. do not edit them by hand |
| hosts/ | reference harnesses for the web host, a C host, and a Python host |
| scripts/release/ | local bundler and installer. nothing is uploaded |
| editors/cursor/ | local Cursor extension for `.jb` files. it is not published |
| docs/adr/0002-post-quantum.md | the crypto decision, and the defaults `jb-rt-crypto` implements |

## command

`jb` (`tools/cli`) is the one command. `check` and `fmt` call `jb-fmt`. a v0.3 sentence file is diagnosed and laid out there. a v0.2 file also runs the parser and type checker in `tools/checker` (`jb-check`): `fmt` reprints that tree, and `check` reports its diagnostics. `build` calls `jb-codegen`. `pkg` and `lsp` run `jb-pkg` and `jb-lsp` from `JB_TOOL_DIR`, the directory next to `jb`, or `PATH`.

```text
jb check <path> [--json]
jb fmt <path> [--check]
jb build <path> --target native|wasi|browser [-o <out>] [--emit-host ts|c|py|swift|kt] [--host-out <path>] [--emit-bindings ts] [--bindings-out <path>]
jb pkg <args>
jb lsp
```

exit 0 is ok. exit 1 is a compile, check, or format failure. exit 2 is a usage error.

`check` reads one file, or `main.jb` inside a directory. `--json` prints `file`, `ok`, and `diagnostics` (code, message, line, column, end, suggestion).

`fmt` writes the canonical layout. `--check` prints the path and exits 1 when a file would change. a directory means the `.jb` files in that directory.

`build --target native` asks the host clang for its triple. this backend accepts `x86_64-pc-linux-gnu` and rejects any other host triple. `wasi` is `wasm32-wasip1`. `browser` is `wasm32-unknown-unknown`, with no WASI imports. the default output is the file stem for native, and the stem plus `.wasm` for the two wasm targets. `jb build` passes optimization level 0 and does not put the crypto archive on the link line unless the program calls `crypto`.

`--emit-host` writes one ABI v1 contract beside the artifact, or at `--host-out`:

| flag | file |
|---|---|
| `ts` | `junebug-host.d.ts` |
| `c` | `junebug-host.h` |
| `py` | `junebug_host.py` |
| `swift` | `JunebugHost.swift` |
| `kt` | `JunebugHost.kt` |

the five files describe the same functions and ABI 2.1. ios (swift), android (kotlin), and a C host include those contracts. they are not runs on those devices.

`--emit-bindings ts` writes one TypeScript file for the program's own `State`, `Action`, request and effects types, and an `encodeAction(action)` helper that returns `{name, fields}`. The default path sits beside the artifact with `.bindings.ts` in its name, or use `--bindings-out <path>`. A 2.1 state module also publishes the same contract at runtime through `jb_schema`.

`jb pkg` is `jb-pkg`:

```text
jb-pkg init [--name NAME] [--kind lib|bin] [DIR]
jb-pkg resolve [DIR]
jb-pkg verify --root FILE [--root FILE] [--revocation FILE] [DIR]
jb-pkg sign package --key FILE --cert FILE [DIR]
jb-pkg sign release-key --root-key FILE --public FILE --out FILE
jb-pkg sign revocation --root-key FILE --key-id HEX --out FILE
jb-pkg keygen root --secret FILE --public FILE
jb-pkg keygen release --secret FILE --public FILE
```

`resolve` writes `junebug.lock` version 1. each package records `blake3` and `sha3-256`. `sign package` signs the raw concatenation of those two digests with ML-DSA-65. the root key is SLH-DSA-SHAKE-256s and signs the release key, not each package.

install and build scripts are rejected. the keys are `build`, `build-script`, `install`, `install-script`, `postinstall`, `preinstall`, `prepare`, `script`, and `scripts`. `jb-pkg` reports JB4003, `install and build scripts are not allowed.` (`tools/pkg/src/manifest.rs`). SPEC §12.3 already says there is no install script and no build-time code execution. SPEC §11.5 still defines JB4003 as unknown module. numbering this ban as JB4003 under SPEC §12.4 will be proposed. this tree does not edit the approved spec to do that.

`jb lsp` speaks the language server protocol on stdin and stdout, and takes no arguments. diagnostics, quick fixes, semantic tokens, and formatting come from `jb-fmt`.

## hosts

`hosts/verify-all.sh` runs the three reference harnesses and exits 0 only when each one does.

- `hosts/web/verify.mjs` compiles hello, the counter, and `tools/codegen/proof/pq.jb` to `wasm32-unknown-unknown`, runs them through `hosts/web/host.mjs` in Node, then in headless Chrome when Chrome is on the machine. a missing Chrome binary skips that step and still runs the Node path.
- `hosts/c/verify.sh` links `hosts/c/main.c` against a native linux artifact and checks hello and the post-quantum proof program.
- `hosts/python/verify.py` compiles hello to a native shared library and calls `jb_entry` with ctypes.

## release

`scripts/release/bundle.sh` writes `dist/junebug-<version>-<target>.tar.gz` and `dist/SHA256SUMS`. the version defaults to the first version heading in CHANGELOG.md. the archive holds the release binaries (`jb` when that build produced it, plus `jb-fmt`, `jb-lsp`, `jb-pkg`, `jb-codegen`), `editors/cursor/junebug-<version>.vsix`, and `manifest.json` (version, target triple, commit SHA, file list). `--sign` signs the manifest bytes with `jb-pkg` (ML-DSA-65 package signature, SLH-DSA-SHAKE-256s release cert) and verifies them. signature bytes stay beside the archive. they are not inside the tarball or `SHA256SUMS`. the script does not upload.

`scripts/release/install-local.sh TARBALL SHA256SUMS` checks the tarball with `sha256sum -c`, copies binaries to `${PREFIX:-$HOME/.local/bin}`, and prints `cursor --install-extension` for the bundled vsix. it does not run cursor.

`scripts/release/test-release.sh` checks that pair locally: checksums, tamper rejection, install, and ML-DSA-65 verification of the manifest.

## crypto

`jb-rt-crypto` is a second static library beside the C runtime. `jb-codegen` adds `libjb_rt_crypto.a` only when the LLVM text names `jb_rt_crypto_prove` or `jb_crypto_`. hello and words do not. `tools/codegen/tests/execute.rs` puts the unused archive on the link line and checks that those two programs stay the same size on linux native, WASI, and the browser module. the growth is 0 bytes.

defaults from `tools/rt-crypto/src/lib.rs` and `tools/rt-crypto/src/kinds.rs`:

| job | default |
|---|---|
| KEM | ML-KEM-768. ML-KEM-1024 is the other named set |
| signature | ML-DSA-65. ML-DSA-87 is the other named set. packages and releases use ML-DSA-65 |
| root | SLH-DSA-SHAKE-256s |
| cipher | XChaCha20-Poly1305 |
| hashes | BLAKE3, SHA-3-256, SHAKE256, HKDF-SHA3-256 |
| lockfile | BLAKE3-256 and SHA-3-256, signed with ML-DSA-65 |

`crypto.hybrid` (X25519 with ML-KEM-768) is specified and not built. whether that module ships in v1 is still open.

## checks

```sh
python3 -m venv .venv && .venv/bin/pip install -r requirements.txt
.venv/bin/python tools/conformance.py      # all checks; exits 1 on any failure
.venv/bin/python tools/build_spec.py --check
.venv/bin/python experiments/tokens.py     # token tables (downloads tokenizer files on first run)
cargo run --manifest-path tools/Cargo.toml -p jb-docs -- generate
cargo run --manifest-path tools/Cargo.toml -p jb-docs -- check
cargo run --manifest-path tools/Cargo.toml -p jb-conformance -- doctest
```

`docs/` is generated from the grammar and SPEC.md. the check is local. github actions does not run it.

github actions runs `tools/conformance.py` and `tools/build_spec.py --check` on every push and pull request (`.github/workflows/ci.yml`). a red run does not merge. the last local count is in `conformance/last-run.txt`. that workflow does not run `hosts/verify-all.sh` or the codegen execute tests.

JCP-0001 through JCP-0004 are folded into SPEC 0.2.0. JCP-0005 through JCP-0010 are folded into SPEC 0.3.0 (`changes/`). the screen evidence is under `spikes/jcp-0001`. the speed evidence is under `spikes/jcp-0003` and is not re-run by the conformance suite. the crypto measurements that chose the crates are under `spikes/jcp-0009`.
