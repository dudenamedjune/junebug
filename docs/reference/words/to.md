# to

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `to`.

This word is one keyword.

The concept map files this word under values.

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
| [JB1005](../errors/JB1005.md) | another language's keyword (the hint says what to write) | Write the junebug word named in the message. |

## Foreign spellings

| written | code | answer |
| --- | --- | --- |
| fn, function, def | [JB1005](../errors/JB1005.md) | the junebug construct, named in the hint |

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
