# mod

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `mod`.

This word is one keyword.

The concept map files this word under values.

## Grammar

The grammar rule is mul_op.

```ebnf
mul_op         = "*" | "/" | "mod" ;
```

## Meaning

The type rule is in SPEC §8.1.

The evaluation rule is in SPEC §9.8.

mod takes the sign of the dividend, so -5 mod 2 is -1.

Integer overflow panics with JB5001.

Division by zero panics with JB5003.

## Lowering

The syntax tree node is bin.

The op field is mod.

- [bin](../nodes/bin.md)

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB0002](../errors/JB0002.md) | another language's operator (the hint names the junebug word, and a span edit applies it) | Write the junebug word for that operator. |
| [JB5003](../errors/JB5003.md) | division by zero | Do not divide or take mod by zero. |
| [JB5001](../errors/JB5001.md) | overflow | Stay inside the Int range. |

## Foreign spellings

| written | code | answer |
| --- | --- | --- |
| % | [JB0002](../errors/JB0002.md) | `is` `is not` `and` `or` `not` `mod` `or else` `gives` |

## Example

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  5 mod -2
```

```output
1
```
