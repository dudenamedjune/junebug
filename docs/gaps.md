# Candidate buggies

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../SPEC.md)

These notes are candidates for June.

They are not filed changes.

## No per-node LLVM or Wasm form

SPEC §2.6 names LLVM and Wasm as the release path.

No section gives a per-node LLVM form.

No section gives a per-node Wasm form.

This is a candidate buggy.

## No IR between the checker and the targets

The pipeline has a checker and then a target.

No section defines an IR between them.

This is a candidate buggy.

## No decision record for null

Section 17.1 has no decision row for null.

Question q14 keeps the name Nothing.

Section 7.4 rejects the spellings null, nil, and None.

No decision says why there is no null value.

This is a candidate buggy.

## No adapter function signature

Section 14.8 says an adapter receives nodes.

It sends typing, switching, and hearing.

No section gives a function signature for that adapter.

This is a candidate buggy.

