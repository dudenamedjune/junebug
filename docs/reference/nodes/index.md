# index

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `index`.

This is a syntax tree node kind.

This node is in the expressions group.

The fields from SPEC §6 are quoted below.

> {obj, idx}

## Grammar

The grammar rule is postfix_expr.

```ebnf
postfix_expr   = primary { postfix } ;
```

## Meaning

The type rule is in SPEC §9.8.

## Lowering

The syntax tree node is index.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB5002](../errors/JB5002.md) | index out of range | Use an index that is in range. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The formatter prints this text.

```junebug fmt
to main
  items[0]
```

```output
to main
  items[0]
```
