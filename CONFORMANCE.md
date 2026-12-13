# junebug v0.2.0 conformance plan

every normative statement in SPEC.md maps to at least one test here. a conforming implementation passes all of them. **built** tests run today with `tools/conformance.py` (last run: `conformance/last-run.txt`, 228 passed, 0 failed). **planned** tests need the rest of the compiler, the interpreter or the package manager (SPEC §1.4). the operator rules are built in `tools/checker` and `conformance/ops/`. generated docs in `docs/` are checked locally with `cargo run --manifest-path tools/Cargo.toml -p jb-docs -- check` and `cargo run --manifest-path tools/Cargo.toml -p jb-conformance -- doctest`. every keyword, node kind, and JB code has a page, and every fenced sample runs. github actions does not run that gate.

## test kinds

| kind | form | pass condition |
|---|---|---|
| grammar | script over `grammar/*.ebnf` | no undefined, unused or duplicate rules, and SPEC.md embeds the files verbatim |
| formatter | `.jb` examples and a messy variant of each | the formatter contract of SPEC §7.2: canonical, idempotent, comment-preserving, tree-preserving |
| negative | `conformance/negative/*.jb`, first line `-- expect: CODE` | the build fails with exactly that code |
| core | `conformance/core/*.jb`, first line `-- expect: CODE` or `clean` | the core checker reports exactly that code |
| run | `examples/*/main.jb` plus `expected.txt` | stdout equals `expected.txt`. today this is checked through the ts twin |
| profile | a program plus a profile | the expected rule fires with the expected severity. the fix applies, is canonical, and clears the finding |
| package | a directory with `junebug.toml` | the expected code, or the expected lock file |
| doc | the runner reads SPEC.md and the other docs | every `§` reference resolves, SPEC.md is current, nothing of the cut design remains |

## section map

| § | requirement | test | status |
|---|---|---|---|
| 4.1 | tabs rejected | negative/lex-tab.jb → JB0001 | built |
| 4.4 | unknown escape rejected | negative/lex-escape.jb → JB0001 | built |
| 4.4 | unterminated text rejected | negative/lex-unterminated.jb → JB0001 | built |
| 4.4 | interpolation and escapes survive formatting | formatter: 02-config, 05-counter | built |
| 4.2 | reserved word used as a name → JB0003 | negative/reserved-name.jb (`let fn be 1`) | planned |
| 4.5, 7.2 | comments and end-of-line notes kept by the formatter | formatter: every example | built |
| 4.6 | indent not a multiple of two → JB0001 | negative/lex-indent.jb | built |
| 4.6 | `.` continuation lines | formatter: 02-config, 06-words | built |
| 4.7 | blank-line runs collapse to one | formatter: messy variant of every example | built |
| 5.2 | grammar closed | tools/check_ebnf.py | built |
| 5.2 | every example parses, no ambiguity | tools/parse_examples.py (earley, `ambiguity=explicit`) | built |
| 5.2 | every `junebug` code block in SPEC.md parses | runner: SPEC block check | built |
| 5.3 | reassignment → JB1002 | negative/reassign.jb, examples/violations/reassign.jb | built |
| 5.3 | `var` → JB1003, `return` → JB1004 | negative/no-var.jb, negative/no-return.jb | built |
| 5.3 | lambda outside an argument → JB1001 | negative/lambda-not-arg.jb | built |
| 5.3 | comparison doesn't chain → JB1001 | negative/cmp-nonassoc.jb | built |
| 5.3 | missing construction label → JB2008 | negative/unlabeled-ctor.jb | planned |
| 5.3 | function that gives a value ends in a statement without one → JB2014 | negative/no-value.jb | planned |
| 5.4 | precedence table | golden/precedence.jb: 30 expressions whose printed parentheses are fixed | planned |
| JCP-0010 | a `To` with no `answer with` takes the type of its `Answer`. a body that does not determine a type is JB2004 | tools/ir/tests/fixtures/prose-state.jb, tools/checker unit tests | built |
| JCP-0010 | `Say` of a non-text value prints its description | tools/ir/tests/fixtures/say-description.jb, tools/codegen/tests/execute.rs `say_non_text_prints_description` | built |
| JCP-0010 | a type or a function beside a screen is JB1001 | conformance/negative/screen-beside.jb | built |
| JCP-0010 | a title names a real field. an unknown name is JB2005. a mismatched type is JB2003. an empty table does not determine a type and is JB2004 | conformance/negative/title-unknown.jb, title-mismatch.jb, title-undetermined.jb | built |
| JCP-0010 | a prose `To` with no `Answer` is JB2004 | conformance/negative/to-no-answer.jb | built |
| JCP-0010 | a second screen is JB1001 | conformance/negative/two-screens.jb | built |
| JCP-0010 | `Add`, `Subtract`, and `Change` outside a click are JB1001 | conformance/negative/click-add.jb, click-subtract.jb, click-change.jb | built |
| 6.2 | node kinds named by profile queries exist | profile checker: every query in june's profile resolves | built |
| 7.2 | formatter is canonical, idempotent, comment-preserving and tree-preserving | tools/fmt_check.py: 19 files, plus messy variants | built |
| 7.2 | fixed programs from profile fixes are formatter output | runner: 3 fixes | built |
| 7.3 | inline vs block `if` chosen by position | formatter: 03-shapes, 04-eval, 05-counter | built |
| 7.3 | chain break rule | formatter: 02-config (breaks), 03-shapes (doesn't) | built |
| 7.4 | `==`, `&&` and the other foreign operators → JB0002 with the junebug word | negative/foreign-eq.jb, foreign-and.jb, let-equals.jb | built |
| 7.4 | the span edit of a foreign operator makes the program parse | runner: foreign-eq, foreign-and | built |
| 7.4 | `const`, `class`, `while` → JB1005 with a hint | negative/foreign-const.jb, foreign-class.jb, foreign-while.jb | built |
| 8.1 | int overflow panics JB5001, `/` truncates toward zero, `mod` takes the sign of the dividend, minimum `Int` divided by `-1` is JB5001, minimum `Int` modulo `-1` is 0, `mod` by 0 is JB5003 | conformance/ops/golden.json, ops/value/int-mod.jb | built |
| 8.1 | float arithmetic does not panic. nan compares false. `-0.0 < 0.0` is false. float `mod` truncates toward zero | conformance/ops/golden.json, ops/value/float-div.jb, float-nan-cmp.jb, float-negzero.jb, float-mod.jb | built |
| 8.4 | a payload-less enum orders by declaration order, first case lowest | conformance/ops/golden.json, ops/value/enum-order.jb, enum-later.jb | built |
| 8.1 | no int → float conversion → JB2003 | negative/int-to-float.jb | planned |
| 8.2.2 | passing a derived `let` to a constructor → JB2009 | negative/ctor-derived.jb | planned |
| 8.3 | enum construction is qualified, patterns are bare | run: 04-eval, 05-counter | built (ts twin) |
| 8.4 | missing protocol requirement → JB2010 | negative/missing-req.jb | planned |
| 8.4 | `Plain` rejects a function value in a store's state or action | negative/store-not-plain.jb | planned |
| 8.4 | protocol default bodies and dispatch | run: 03-shapes | built (ts twin) |
| 8.5 | generic constraint | run: 03-shapes `biggest` | built (ts twin) |
| 8.6 | `T or E or nothing` → JB1001, `T or T` → JB2013 | negative/or-nest.jb, negative/or-same.jb | planned |
| 8.8 | empty literal without context → JB2004 | negative/empty-list.jb | planned |
| 8.10 | structurally equal declared types are different types → JB2003 | negative/nominal.jb | planned |
| 8.11 | `is not nothing` narrows a name, a member path, and after `guard` | run: 10-narrowing (parses and its ts twin runs) | built (ts twin) |
| 8.11 | a call is not narrowed → JB2003 | negative/narrow-call.jb | planned |
| 9.2 | a name bound again in the same function → JB2012, one failing program per binding kind, each with a fixed version that builds clean: inner `let` in a loop, inner `let` in an `if` branch, a `let` reusing a parameter, a `for each` variable, a lambda parameter, a match binder, same-block `let` | shadow/let-in-loop.jb, shadow/let-in-if.jb, shadow/param.jb, shadow/for-var.jb, shadow/lambda-param.jb, shadow/match-binder.jb, shadow/same-block.jb (+ `.fixed.jb`) | built |
| 9.2 | sibling scopes may reuse a name | shadow/sibling-ok.jb (clean) | built |
| 9.2 | the rename fix renames the later binding and its uses, and the result has no JB2012 | runner: apply the span edits of every shadow finding | built |
| 9.2 | no worked program or study item has a JB2012 finding (except study item s3, which is retired) | runner | built |
| 9.3 | `and` skips on false, `or` skips on true. a non-`Bool` operand is JB2016 | conformance/ops/negative/and-int.jb, and-right.jb, or-text.jb, not-float.jb, or-nothing.jb, and-failure.jb, not-maybe.jb, ops/golden.json | built |
| 9.3 | left-to-right evaluation of effects | run/eval-order.jb | planned |
| 9.4 | `guard`, `try`, `fail`, `or else` | run: 02-config, 04-eval, 07-tests | built (ts twin) |
| 9.4 | `try` of a non-or value is JB2018 and is not also JB2007. a mismatched enclosing `gives` is JB2007 | conformance/ops/negative/try-int.jb, try-int-gives-or.jb, try-gives-plain.jb, try-wrong-failure.jb | built |
| 9.4 | `or else` on a non-or left is JB2019. a pair with no result type is JB2020. the result types of §9.4 hold | conformance/ops/negative/orelse-int.jb, orelse-text.jb, orelse-failures.jb, orelse-unwrap.jb, orelse-fail.jb, orelse-maybe.jb, orelse-to-result.jb, try-ok.jb | built |
| 9.4 | `try` in a function that can't fail → JB2007 | negative/try-nofail.jb | planned |
| 9.5 | non-exhaustive match → JB2001 with the missing cases listed. unreachable arm → JB2002 | negative/match-missing.jb, negative/match-dead.jb | planned |
| 9.7 | effect in a lambda, a derived let or a top-level let → JB2011 | core/lambda-effect.jb, derived-effect.jb, toplevel-effect.jb, examples/violations/effect-in-lambda.jb | built |
| 9.7 | a pure lambda is clean, and no worked program has an effect in a pure position | core/pure-ok.jb, runner: every example | built |
| 9.7 | an effectful named function passed as a callback → JB2011 | negative/callback-effect.jb | planned |
| 9.6 | `is` is strict. `1 is 1.0` is JB2003. `nan is nan` is false. `-0.0 is 0.0` is true. `Map` and `Set` equality ignores order | conformance/ops/negative/is-int-float.jb, is-nothing.jb, cmp-payload.jb, ops/golden.json, ops/value/float-nan-is.jb, float-zero-is.jb | built |
| 9.7 | `init` or `update` that performs an effect → JB2011. a pure `update` is clean | core/view-effect.jb, core/view-pure.jb | built |
| 9.8 | out-of-range index → JB5002, exit code 70 | run/index-panic.jb | planned |
| 9.9 | `jb test` output format | run: 07-tests (`expected.txt`), ts twin with `node --test` | built (ts twin) |
| 10 | no observable identity; `with` shares structure invisibly | run/value-semantics.jb | planned |
| 10.6 | a cached pure call and an uncached one give the same result | run/memo-equal.jb, an implementation with the cache switched on and off | planned |
| 11.2 | dropped result → JB2006 | negative/dropped-result.jb | planned |
| 11.4 | diagnostic json fields and order, with no removed field | runner: every `*.diagnostics.jsonl` | built |
| 12.1 | qualified imports | run: 08-modules | built (ts twin) |
| 12.2 | using a non-exported name → JB4004. import cycle → JB4002 | pkg/private-name/, pkg/cycle/ | planned |
| 12.3 | mvs picks the max of the minimums | pkg/mvs-diamond/ | planned |
| 12.4 | gated function without its capability → JB4001 | pkg/no-fs-capability/ | planned |
| 13.2 | each rule's bad example fires and its good example passes | runner: 5 rules × 2 | built |
| 13.3 | `>>` doesn't cross function boundaries | profile/nested-if-across-fn.jb (no finding) | planned |
| 13.4 | unknown fact → JB3103. `effectful` is a fact, not a profile rule | runner | built |
| 13.5 | must fails the build, prefer warns, allow is silent | runner: violations and clean examples | built |
| 13.6 | conflict without a resolve entry → JB3101. with one → lock | runner: examples/team | built |
| 13.6 | the team example's copy of june's profile is the real one | runner | built |
| 13.6 | duplicate rule id → JB3102. stale lock → JB4005 | profile/dup-id/, profile/stale-lock/ | planned |
| 13.7 | each fix applies, is canonical, and clears the finding | runner: 3 fixes | built |
| 13.8 | every must-rule in june's profile has a program that fails to build | runner: 3 of 3 | built |
| 14 | every stdlib surface block parses | runner: SPEC block check | built |
| 14.3 | `scan` includes start. `sortedBy` is stable. maps iterate in insertion order. `take` | run: 05-counter, 06-words, 09-store | built (ts twin) |
| 14.3 | a `Float` key, including a struct, enum, list, maybe or derived `let` that contains one, is JB2017. a function key is JB2003. a `Float` value is allowed. updating a key does not move it | conformance/ops/negative/map-float-key.jb, set-float.jb, map-struct-float.jb, set-enum-float.jb, map-nested.jb, map-list-float.jb, map-maybe-float.jb, field-map-float.jb, map-derived-float.jb, map-fn-key.jb, map-float-value.jb, ops/golden.json | built |
| 14.6 | a state module parses, and `update` stays pure | SPEC block check, core/view-pure.jb, core/view-effect.jb | built |
| 14.6 | a prose state module with no `main` exports `jb_state` and `jb_event` and replays `stay` and `addOne` | tools/ir/tests/fixtures/prose-state.jb, tools/codegen/tests/screen.rs `prose_state_replays_events` | built |
| 14.7 | `Effect` and `Receipt` parse. the runtime action is `hearing`, and the wait effect is `wait` | SPEC block check | built |
| 14.8 | no bitwise token. `&` is JB0001 | conformance/negative/no-bitwise.jb | built |
| 14.5 | the store derives `state` and `history` from the action log, and `rewound` restores an earlier state | run: 09-store (expected.txt, 7 lines), ts twin | built (ts twin) |
| 15 | every worked program has a ts twin that prints `expected.txt` | runner: 10 programs | built |
| 16 | SPEC.md is regenerated from its sources | `tools/build_spec.py --check` | built |
| 16 | every `§` reference in SPEC.md, the profile, README and the study names a real section | runner | built |
| 16 | nothing of the 0.1.0 second syntax or tree storage remains in docs or tools, and none of its files remain | runner (a word list, see `tools/conformance.py`) | built |

## must-rule coverage (june.junebug-profile)

| rule | failing program | diagnostic | fix verified |
|---|---|---|---|
| june.no-nested-if | examples/violations/nested-if.jb | JB3001, line 4 | yes |
| june.derive-dont-store | examples/violations/two-truths.jb | JB3001, line 8 | yes |

core rules with a failing program: reassignment (JB1002, examples/violations/reassign.jb), shadowing (JB2012, examples/violations/shadowing.jb, formerly the must-rule june.no-outer-mutation), effect in a lambda (JB2011, examples/violations/effect-in-lambda.jb), a foreign operator (JB0002, conformance/negative/foreign-eq.jb).

## for the phase 2 implementation

- golden files per stage: tokens, syntax tree, typed tree, ir, and target output, each under `conformance/golden/<stage>/`. a stage change that alters a golden file fails until the file is updated in the same commit.
- fuzz the parser with the generated grammar (grammar-based generation from §5.2 plus byte mutation of the examples). invariants: never crash, every input either parses or produces a JB0xxx/JB1xxx diagnostic with a valid line, and everything that parses formats to a fixed point (§7.2).
- the runner's exit code gates merges. nothing merges red.
