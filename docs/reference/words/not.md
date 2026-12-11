# not

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `not`.

This word is one keyword.

The concept map files this word under values.

## Grammar

The grammar rule is not_expr.

```ebnf
not_expr       = "not" not_expr | cmp_expr ;
```

## Meaning

The type rule is in SPEC §8.9.

The evaluation rule is in SPEC §9.3.

not true is false.

not false is true.

## Lowering

The syntax tree node is not.

- [not](../nodes/not.md)

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB0002](../errors/JB0002.md) | another language's operator (the hint names the junebug word, and a span edit applies it) | Write the junebug word for that operator. |
| [JB2016](../errors/JB2016.md) | `and`, `or` or `not` given a non-`Bool` | Pass Bool to and, or, and not. |

## Foreign spellings

| written | code | answer |
| --- | --- | --- |
| ! | [JB0002](../errors/JB0002.md) | `is` `is not` `and` `or` `not` `mod` `or else` `gives` |

## Example

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  not false
```

```output
true
```
