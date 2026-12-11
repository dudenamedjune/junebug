# Pre-codegen notes

status: **notes, 2026-12-11.** this file is not a spec change. SPEC.md and `grammar/*.ebnf` are unchanged.

§16.2 puts a proposal in `changes/JCP-nnnn.md`. the drafts are JCP-0005, JCP-0006, JCP-0007 and JCP-0008. `docs/adr/0001-targets.md` listed the same items as unfiled notes. this branch files the ones that have to be spec text. the ADR stays the decision record.

gap 3 in `docs/gaps.md` (why there is no null) is left as it is.

## call

| item | call |
|---|---|
| JCP-0005 minimum `Int` | accept. the source spelling is `Int.min`. the digits `-9223372036854775808` are JB0004 |
| JCP-0006 corner descriptions | accept. `inf`, `-inf`, `nan`, `-0.0`, `0.0`, and bool `true` / `false` |
| JCP-0007 panic bytes | accept. one json object on the program's stderr, exit 70. tool diagnostics stay on stdout |
| JCP-0008 adapter signature | accept the two names and the direction before `jb-rt` links them. the byte layout, a WIT package, and a `.d.ts` wait |
| gap 1 and gap 2 | do not file. they are `jb-ir` and the LLVM / Wasm emitters |

if all four drafts are accepted together, the bump is minor, to 0.3.0, because `Int.min` is a library addition. the other three are clarifications. none of them changes the meaning of a tree the spec already gives a value.

hello and words can be lowered before JCP-0008. the witness stdout needs JCP-0006 (`inf`, `nan`). the two panic programs need JCP-0007. the minimum-`Int` runtime test can pass the bits to the oracle until `Int.min` exists, and a `.jb` file cannot name that value until JCP-0005 is folded.

## gap 1. no per-node LLVM or Wasm form

`docs/gaps.md` asks for a per-node LLVM form and a per-node Wasm form. §2.6 names both targets. no section shows the instructions.

that form is the emitters. it is not a spec section.

`jb-codegen` reads one typed IR and writes LLVM IR text. clang compiles that text for the host triple, for `wasm32-wasip1`, and for `wasm32-unknown-unknown`. each `Op` and each `Term` has one lowering:

| IR | LLVM | Wasm |
|---|---|---|
| `AddInt`, `SubInt`, `MulInt`, `NegInt` | `llvm.sadd.with.overflow.i64` and the sub, mul, and negation twins | `i64.add`, `i64.sub`, `i64.mul` only after an overflow check |
| overflow | `jb_panic` with JB5001 | the same call. a trap is not a JB code |
| `DivInt`, `ModInt` | the check runs first. then `sdiv` or `srem`. neither instruction is emitted for a zero divisor. `sdiv` is not emitted for the minimum `Int` divided by `-1` | the same check, then `i64.div_s` or `i64.rem_s`. `i64.div_s` traps on both bad pairs, so the check runs first |
| `AddFloat`, `SubFloat`, `MulFloat`, `DivFloat`, `NegFloat` | the ieee op, with no `nnan`, no `ninf`, and no fast-math flags | the same |
| `ModFloat` | `jb_fmod_trunc` | the same helper. not `frem`, and not a bare remainder |
| `Panic` | `jb_panic`. not `unreachable` on a poison value | the same |
| `Branch` | blocks. `try`, `or else`, `and`, and `or` are branches, so a skipped operand does not run | the same. no exception proposal and no `invoke` |

SPEC stays semantic. the value oracle stays `tools/checker/src/total/eval.rs`. the proof gate in the ADR is what checks the emitters. a per-node table in SPEC.md would be a second copy of this lowering.

## gap 2. no IR between the checker and the targets

the pipeline is source, syntax tree, checker, typed IR, LLVM text, clang.

`jb-ir` is the boundary. it is the only codegen input. `tools/checker/src/node.rs` stays the syntax tree. codegen does not read it. `tools/checker/src/total/eval.rs` stays the value oracle. it is not the runtime.

the shape the ADR records, which this note does not copy into the spec:

- a `Module` is functions. a function has typed parameters, a result type, and blocks.
- a block is instructions plus a terminator: `Return`, `Branch`, or `Panic { code }`. the panic codes are 5000, 5001, 5002 and 5003.
- `Ty` is `Int`, `Float`, `Bool`, `Text`, `Nothing`, `Never`, `List`, `Map`, `Set`, `Or`, `Named`, `Func`. `Or.fail` is absent when the other arm is `nothing`.
- `Op` has the checked integer ops and the ieee float ops. there is no unchecked integer add. `DivInt` and `ModInt` are the checked forms. `ModFloat` means `jb_fmod_trunc`.
- `CallRt` is `jb_print`, `jb_panic`, and the map and set helpers.
- `Span` on an instruction is the file, line, and column for the diagnostic and for DWARF.

a later cranelift backend, if one is asked for, reads this IR. it does not grow a second tree.

the struct will move as the checker grows. SPEC.md promises values, not a compiler layout. the IR's job is to keep a second semantics from appearing. that job is a crate, checked by the oracle and the proof gate.
