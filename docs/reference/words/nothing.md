# nothing

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `nothing`.

This word is one keyword.

The concept map files this word under values.

## Grammar

The grammar rule is primary.

```ebnf
primary        = INT | FLOAT | text | "true" | "false" | "nothing" | "self"
               | LNAME | UNAME | list_lit | "(" expr ")" ;
```

## Meaning

The type rule is in SPEC §8.1.

The evaluation rule is in SPEC §8.6.

> no exceptions means no unwinding tables on wasm and native. ints are 64-bit with checked overflow (§8.1). js needs bigint or a checked double path for this. that cost is accepted and noted for the target adr.

## Lowering

The syntax tree node is nothing.

- [nothing](../nodes/nothing.md)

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
| null, nil, None | [JB1005](../errors/JB1005.md) | the junebug construct, named in the hint |

## Example

The formatter prints this text.

```junebug fmt
to main
  nothing
```

```output
to main
  nothing
```
