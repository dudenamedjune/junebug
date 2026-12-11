# gives

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `gives`.

This word is one keyword.

The concept map files this word under types.

## Grammar

The grammar rule is fn_head.

```ebnf
fn_head        = "to" LNAME [ "(" [ params ] ")" ] [ "gives" type ] [ where_clause ] ;
```

## Meaning

The type rule is in SPEC §8.7.

The evaluation rule is in SPEC §9.1.

## Lowering

The syntax tree node is fn.

- [fn](../nodes/fn.md)

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB0002](../errors/JB0002.md) | another language's operator (the hint names the junebug word, and a span edit applies it) | Write the junebug word for that operator. |
| [JB2014](../errors/JB2014.md) | block or `if` without a value | End the function with a value of the gives type. |

## Foreign spellings

| written | code | answer |
| --- | --- | --- |
| -> | [JB0002](../errors/JB0002.md) | `is` `is not` `and` `or` `not` `mod` `or else` `gives` |

## Example

The formatter prints this text.

```junebug fmt
to double(n: Int) gives Int
  n
```

```output
to double(n: Int) gives Int
  n
```
