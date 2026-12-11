# fail

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `fail`.

This is a syntax tree node kind.

This node is in the expressions group.

The fields from SPEC §6 are quoted below.

> {x}

## Grammar

The grammar rule is fail_expr.

```ebnf
fail_expr      = "fail" expr ;
```

## Meaning

The type rule is in SPEC §8.6.

> no exceptions means no unwinding tables on wasm and native. ints are 64-bit with checked overflow (§8.1). js needs bigint or a checked double path for this. that cost is accepted and noted for the target adr.

The evaluation rule is in SPEC §9.4.

## Lowering

The syntax tree node is fail.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB2006](../errors/JB2006.md) | dropped result | Make the failure type match the gives clause. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The formatter prints this text.

```junebug fmt
to main gives Int or Text
  fail "no"
```

```output
to main gives Int or Text
  fail "no"
```
