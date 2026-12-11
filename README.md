# junebug v0.2.0 (2026-12-11)

one syntax: the `.jb` text is the program. one formatter. goals, ranked: it reads like a book, then an ai agent can move quickly in it (SPEC §1.2). the release path is native code through llvm, and wasm. react is an optional view adapter (SPEC §2.6, §14.8).

| file | what |
|---|---|
| SPEC.md | the spec. generated: edit `spec/SPEC.src.md`, then run `tools/build_spec.py` |
| CHANGELOG.md | what changed in each draft |
| june.junebug-profile | june's belief profile (team-shareable rules) |
| grammar/ | `syntax.ebnf` and `lexical.ebnf`. SPEC.md embeds them verbatim |
| examples/ | ten worked programs (`.jb`, `.ts`, `.swift`, `expected.txt`), violations, and a team setup |
| experiments/ | `tokens.py` writes `RESULTS.md` and `results.json` |
| READABILITY-STUDY.md, study/ | study protocol (not run) and built materials |
| CONFORMANCE.md, conformance/ | section-to-test map, negative and core tests, last run |
| tools/ | the phase 2 compiler frontend, in Rust (`tools/checker`, `tools/conformance`, `tools/docs`), plus the python grammar check and spec build |
| docs/ | generated reference, language map, and guides for spec 0.2.0. do not edit by hand |

run everything:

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

github actions runs `tools/conformance.py` and `tools/build_spec.py --check` on every push and pull request (`.github/workflows/ci.yml`). a red run does not merge. the last local count is in `conformance/last-run.txt`.

JCP-0001 through JCP-0004 are folded into SPEC 0.2.0 (`changes/`). the screen evidence is under `spikes/jcp-0001`. the speed evidence is under `spikes/jcp-0003` and is not re-run by this suite.
