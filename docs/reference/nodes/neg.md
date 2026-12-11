# neg

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `neg`.

This is a syntax tree node kind.

This node is in the expressions group.

The fields from SPEC §6 are quoted below.

> {x}

## Grammar

The grammar rule is unary_expr.

```ebnf
unary_expr     = "-" unary_expr | "try" unary_expr | postfix_expr ;
```

## Meaning

The type rule is in SPEC §8.1.

The evaluation rule is in SPEC §9.8.

## Lowering

The syntax tree node is neg.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB5001](../errors/JB5001.md) | overflow | Stay inside the Int range. |
| [JB5003](../errors/JB5003.md) | division by zero | Do not divide or take mod by zero. |
| [JB2003](../errors/JB2003.md) | type mismatch, including `is` of two types, a non-`Comparable` ordered compare, and a function used as a `Map` or `Set` key | Use one type. is does not convert. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  -5
```

```output
-5
```
