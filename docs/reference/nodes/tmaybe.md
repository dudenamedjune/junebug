# tmaybe

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `tmaybe`.

This is a syntax tree node kind.

This node is in the types group.

The fields from SPEC §6 are quoted below.

> {of}

## Grammar

The grammar rule is type.

```ebnf
type           = fn_type | base_type [ "or" or_rhs ] ;
```

## Meaning

The type rule is in SPEC §8.6.

> no exceptions means no unwinding tables on wasm and native. ints are 64-bit with checked overflow (§8.1). js needs bigint or a checked double path for this. that cost is accepted and noted for the target adr.

The evaluation rule is in SPEC §8.7.

## Lowering

The syntax tree node is tmaybe.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB2013](../errors/JB2013.md) | `T or T` | Write two different types on the two sides of or. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The formatter prints this text.

```junebug fmt
to f(x: Int or nothing) gives Int
  1
```

```output
to f(x: Int or nothing) gives Int
  1
```
