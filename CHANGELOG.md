# changelog

pre-approval edits (SPEC §16.1). after approval, changes go through numbered JCP proposals only.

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
