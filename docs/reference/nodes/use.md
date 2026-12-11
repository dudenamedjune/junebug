# use

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `use`.

This is a syntax tree node kind.

This node is in the declarations group.

The fields from SPEC §6 are quoted below.

> `path: [LNAME]`, `alias?`, `note?`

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

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB1005](../errors/JB1005.md) | another language's keyword (the hint says what to write) | Write the junebug word named in the message. |
| [JB4003](../errors/JB4003.md) | unknown module | Point use at a module that exists. |
| [JB4002](../errors/JB4002.md) | import cycle | Break the import cycle. |

## Foreign spellings

| written | code | answer |
| --- | --- | --- |
| import | [JB1005](../errors/JB1005.md) | the junebug construct, named in the hint |

## Example

The formatter prints this text.

```junebug fmt
use geometry
```

```output
use geometry
```
