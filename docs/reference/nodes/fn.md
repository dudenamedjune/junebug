# fn

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `fn`.

This is a syntax tree node kind.

This node is in the declarations group.

The fields from SPEC §6 are quoted below.

> `name`, `params: [{name, type}]`, `gives?: type`, `where?: [{var, protocols: [UNAME]}]`, `note?`, `body?: [line]` (absent in a protocol requirement), `export?`

## Grammar

The grammar rule is module.

```ebnf
module         = { top_line } ;
```

## Meaning

The type rule is in SPEC §8.7.

The evaluation rule is in SPEC §9.1.

## Lowering

The syntax tree node is fn.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB1005](../errors/JB1005.md) | another language's keyword (the hint says what to write) | Write the junebug word named in the message. |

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
