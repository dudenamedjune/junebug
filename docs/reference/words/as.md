# as

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `as`.

This word is one keyword.

The concept map files this word under modules.

## Grammar

The grammar rule is use_decl.

```ebnf
use_decl       = "use" module_path [ "as" LNAME ] end_line ;
```

## Meaning

The type rule is in SPEC §12.1.

> `use shapes.geometry` brings the last segment, `geometry`, into scope as a qualifier. `use shapes.geometry as geo` renames it. access is always qualified: `geometry.Point(…)`, `geometry.distance(…)`, and in types `geometry.Point`. there is no wildcard import, so every name's origin is visible in the text (one way, no ambiguity). the prelude (§14.2) is the only unqualified import.

## Lowering

The syntax tree node is use.

- [use](../nodes/use.md)

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

No routed code is attached to this spelling.

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The formatter prints this text.

```junebug fmt
use geometry as geo
```

```output
use geometry as geo
```
