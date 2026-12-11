# Why no null

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../SPEC.md)

Question q14 is in SPEC §17.3.

The spec keeps the name Nothing.

Section 17.1 has no decision row for null.

Section 7.4 rejects the spellings null, nil, and None.

The gap list records that missing decision.

> a separate `Nothing` type and `nothing` value, or swift's `Void`/`()`

> keep `Nothing`. `T or nothing` then reads as a union of a type and that value, and needs no extra concept

- [gaps](../gaps.md)

