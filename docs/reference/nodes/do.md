# do

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `do`.

This is a syntax tree node kind.

This node is in the statements group.

The fields from SPEC §6 are quoted below.

> `expr`, `note?` (an expression statement)

## Grammar

The grammar rule is expr_stmt.

```ebnf
expr_stmt      = expr end_line ;
```

## Meaning

The type rule is in SPEC §6.1.

The evaluation rule is in SPEC §9.1.

## Lowering

The syntax tree node is do.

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
  1
```

```output
to main
  1
```
