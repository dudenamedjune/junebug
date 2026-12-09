# junebug v0.1.2 (approved 2026-12-09)

one syntax: the `.jb` text is the program. one formatter. goals, ranked: it reads like a book, then an ai agent can move quickly in it (SPEC §1.2).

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
| tools/ | throwaway prototype: lexer, lark parser, tree builder, formatter, profile checker, composer, checks |

run everything:

```sh
python3 -m venv .venv && .venv/bin/pip install -r requirements.txt
.venv/bin/python tools/conformance.py      # all checks; exits 1 on any failure
.venv/bin/python tools/build_spec.py --check
.venv/bin/python experiments/tokens.py     # token tables (downloads tokenizer files on first run)
```

github actions runs `tools/conformance.py` and `tools/build_spec.py --check` on every push and pull request (`.github/workflows/ci.yml`). the suite is 107 checks, and a red run does not merge.

JCP-0001 is a draft in `changes/JCP-0001.md`. it is not part of the approved spec. the evidence is under `spikes/jcp-0001`.
