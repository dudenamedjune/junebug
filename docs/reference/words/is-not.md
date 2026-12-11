# is not

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `is not`.

This phrase is one token.

The concept map files this word under values.

## Grammar

The grammar rule is cmp_op.

```ebnf
cmp_op         = "is" | "is not" | "<" | "<=" | ">" | ">=" ;
```

## Meaning

The type rule is in SPEC §8.9.

The evaluation rule is in SPEC §9.6.

is not is false when the two values are equal.

## Lowering

The syntax tree node is bin.

The op field is ne.

- [bin](../nodes/bin.md)

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB0002](../errors/JB0002.md) | another language's operator (the hint names the junebug word, and a span edit applies it) | Write the junebug word for that operator. |
| [JB2003](../errors/JB2003.md) | type mismatch, including `is` of two types, a non-`Comparable` ordered compare, and a function used as a `Map` or `Set` key | Use one type. is does not convert. |

## Foreign spellings

| written | code | answer |
| --- | --- | --- |
| != | [JB0002](../errors/JB0002.md) | `is` `is not` `and` `or` `not` `mod` `or else` `gives` |

## Example

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  1 is not 2
```

```output
true
```
