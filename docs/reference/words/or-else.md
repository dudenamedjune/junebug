# or else

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `or else`.

This phrase is one token.

The concept map files this word under failures.

## Grammar

The grammar rule is orelse_expr.

```ebnf
orelse_expr    = or_expr [ "or else" expr ] ;
```

## Meaning

The type rule is in SPEC §9.4.

## Lowering

The syntax tree node is bin.

The op field is orelse.

- [bin](../nodes/bin.md)

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB0002](../errors/JB0002.md) | another language's operator (the hint names the junebug word, and a span edit applies it) | Write the junebug word for that operator. |
| [JB2019](../errors/JB2019.md) | `or else` whose left operand is not an `or`-type | Pass an or type to the left of or else. |
| [JB2020](../errors/JB2020.md) | `or else` operands with no result type | Make the right side match the left or type. |

## Foreign spellings

| written | code | answer |
| --- | --- | --- |
| ?? | [JB0002](../errors/JB0002.md) | `is` `is not` `and` `or` `not` `mod` `or else` `gives` |

## Example

The checker reports this code and this message.

```junebug diag JB2019 types
to f(n: Int) gives Int
  n or else 0
```

```output
JB2019
`or else` needs an or-type on the left. a plain value is neither nothing nor a failure
```
