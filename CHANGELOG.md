# changelog

0.1.2 was approved on 2026-12-09 (SPEC §16.1). 0.3.0 folds JCP-0005 through JCP-0010. further changes go through numbered JCP proposals only.

## 0.3.0, 2026-12-12: JCP-0005 through JCP-0010 folded in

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
- `jb-rt-crypto` is specified and not linked. hello and words do not link it.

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
