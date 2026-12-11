# plit

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `plit`.

This is a syntax tree node kind.

This node is in the patterns group.

The fields from SPEC §6 are quoted below.

> {value}

## Grammar

The grammar rule is pattern.

```ebnf
pattern        = "_" | "nothing" | literal_pat | LNAME [ "(" binder { "," binder } ")" ] ;
```

## Meaning

The type rule is in SPEC §9.5.

## Lowering

The syntax tree node is plit.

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
to main
  match 1
    1 => 1
    _ => 0
```

```output
to main
  match 1
    1 => 1
    _ => 0
```
