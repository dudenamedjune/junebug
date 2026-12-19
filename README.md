# junebug

![The junebug site home page](assets/site-preview.png)

**A programming language for humans and agents.** Plain sentences that check like a strict compiler and build to native binaries and `.wasm` modules for any host.

`spec 0.3.0` · `host ABI 2.0`

## Why junebug exists

Software is still built with languages and processes designed for a past workflow: a human types every line, a design document is agreed to, and the implementation drifts away from the document underneath. Agents make that gap obvious. A model can read a vault of Markdown, but prose is ambiguous and cannot hold a direction. A language can.

junebug is an attempt to build the language and toolchain for that different workflow:

- **A language for humans and agents, not another pile of prose.** The source reads like a book, but a strict grammar and checker decide what is valid. The program is the shared source of truth; compiler diagnostics are where disagreements get resolved.
- **An explicit tool and trust boundary.** Tools are functions. What a program may touch is named at the boundary and granted deliberately, instead of being assumed by a prompt. Trust grows from inspected, checked capabilities rather than from the cheapest available prompt.
- **The compiler and CI carry the agreement.** Instead of a design that is signed off and then quietly diverges in the code, the rules live in a language that can be checked on every change. CI and human review are explicit gates, not substitutes for a clear contract.
- **Separate domain knowledge from platform engineering.** Domain experts should be able to write rules in their own vocabulary. Engineers should own runtimes, presentation, and system access. The adapter boundary is where the two sides talk to each other.
- **One core, every host.** The same program should run in a browser, from a CLI, or on a server without being rewritten. Presentation and host access belong at the edge (SPEC §2.6, §14.8).
- **Thin, fast feedback.** Time and token budget are design constraints. A small core, deterministic diagnostics, and tiny native and Wasm outputs keep iteration cheap.

## The adapter pattern

The compiler does not know how a program will be shown or where it will run. It lowers one syntax to a pure core of values, `State`, and `Action`. An adapter sits at the boundary and owns the host:

```text
domain author                    compiler                        adapter author
Home screen .jb  ── check ──▶  pure core + typed contract  ──▶  browser / CLI / server
domain words and rules          State, Action, effects           presentation + world
                                         │
                                    ABI 2.0
```

| role | owns | does not own |
|---|---|---|
| domain author | the sentences, state and action names, domain vocabulary, and rules | widgets, network, storage, or a particular runtime |
| compiler | grammar, types, purity, lowering `State` and `Action`, and the ABI contract | presentation or host capabilities |
| adapter author | how state is presented, how input becomes an action, and how host work is performed | domain rules, new syntax, or a second source of truth |

Why this separation works:

- **The contract is data, not widgets.** State leaves the program as data and actions enter it as named values. A DOM tree, a React component, or a JSX syntax tree cannot leak into the language (SPEC §3.2, §14.8).
- **A domain author and a platform engineer can review the same boundary from different sides.** The domain author reads the sentences, state names, and action names. The adapter author reads the generated ABI contract and implements the host against it. When they disagree, the disagreement has a name and a place: a type, an action, or a capability.
- **Domain vocabulary stays with the domain.** Coined words and their meanings live in a vocabulary package checked by the compiler, not hidden inside a host. The adapter receives the lowered symbol; it does not interpret the domain word.
- **Side effects stay at the edge.** The program describes work it wants done as data; the adapter performs it and returns a receipt (SPEC §14.7). Network calls, storage, clocks, and UI events do not become hidden calls inside the core.
- **A host can change without changing the domain.** The program cannot tell which host ran (SPEC §14.8). A web adapter and a backend adapter can share one program, and each one can be tested against the same state and action contract.

Today the renderer half of this boundary is the part exercised end to end: state snapshots go out and nullary action names come in. Payload actions, schema publication, state restore, and the effect channel are the next pieces needed to make the backend side of the same adapter pattern real. See `docs/abi/v1-freeze.md` and SPEC §14.7–§14.8.

## A target program

This is the kind of program the language is aiming at: a domain author describes a home screen in domain words. It uses coined words (`[viewer]`, `[titles]`, `[genre]`, and others), so it is a target example, not yet a program the current tree builds end to end.

```junebug
Home screen.
Say "Welcome back, " followed by the [viewer]'s [name].

Say "Continue watching".
Show the [titles] the [viewer] has started and not finished.

To show a shelf, given a [genre]:
Remember the shelf as the [titles] in the [catalog] that are in the [genre].
Say the [genre]'s [name].
Show the shelf.

Show a shelf for [new releases].
Show a shelf for [comedy].

When the viewer chooses [play]:
Call the action play.
When the viewer [swipes past] a [title]:
Call the action skip.
```

The program says what the screen means and which actions exist. The adapter decides what that looks like and how it is operated: a shelf can be a horizontal rail, a grid, or a spoken list; choosing `play` or swiping past a title can come from a touch screen, a remote, or a test. That is the communication the boundary is meant to create: the domain side owns meaning, the adapter side owns the world.

## Current tree

One syntax: the `.jb` text is the program. One formatter. Goals, ranked: it reads like a book, then an AI agent can move quickly in it (SPEC §1.2). The release path is native code through LLVM, and Wasm. A host owns presentation (SPEC §2.6, §14.8). The host ABI is 2.0 (`docs/abi/v1-freeze.md`).

This tree is spec 0.3.0, commit `9001c14`. `jb --version` prints `0.3.0`. The crates `jb`, `jb-fmt`, and `jb-lsp` are 0.3.0. `jb-codegen`, `jb-pkg`, and `jb-rt-crypto` still say 0.2.0 in their `Cargo.toml`.

Verified runs: Linux native (`x86_64-pc-linux-gnu`), WASI (`wasm32-wasip1` under `wasmtime`), and headless Chrome for the browser module (`wasm32-unknown-unknown`). `hosts/web/verify.mjs` skips Chrome when the binary is absent and still runs the Node path. macOS, Windows, iOS, and Android are not yet verified on target hardware. The Swift and Kotlin files are ABI contracts.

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
| tools/codegen | LLVM codegen, and the five ABI 2.0 host emitters |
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
jb build <path> --target native|wasi|browser [-o <out>] [--emit-host ts|c|py|swift|kt] [--host-out <path>]
jb pkg <args>
jb lsp
```

exit 0 is ok. exit 1 is a compile, check, or format failure. exit 2 is a usage error.

`check` reads one file, or `main.jb` inside a directory. `--json` prints `file`, `ok`, and `diagnostics` (code, message, line, column, end, suggestion).

`fmt` writes the canonical layout. `--check` prints the path and exits 1 when a file would change. a directory means the `.jb` files in that directory.

`build --target native` asks the host clang for its triple. this backend accepts `x86_64-pc-linux-gnu` and rejects any other host triple. `wasi` is `wasm32-wasip1`. `browser` is `wasm32-unknown-unknown`, with no WASI imports. the default output is the file stem for native, and the stem plus `.wasm` for the two wasm targets. `jb build` passes optimization level 0 and does not put the crypto archive on the link line unless the program calls `crypto`.

`--emit-host` writes one ABI 2.0 contract beside the artifact, or at `--host-out`:

| flag | file |
|---|---|
| `ts` | `junebug-host.d.ts` |
| `c` | `junebug-host.h` |
| `py` | `junebug_host.py` |
| `swift` | `JunebugHost.swift` |
| `kt` | `JunebugHost.kt` |

the five files describe the same functions and ABI 2.0. ios (swift), android (kotlin), and a C host include those contracts. they are not runs on those devices.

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
