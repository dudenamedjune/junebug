# lambda

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `lambda`.

This is a syntax tree node kind.

This node is in the expressions group.

The fields from SPEC §6 are quoted below.

> {params: [LNAME], body: expr}

## Grammar

The grammar rule is lambda.

```ebnf
lambda         = lambda_params "=>" expr ;
```

## Meaning

The type rule is in SPEC §8.7.

The evaluation rule is in SPEC §9.1.

## Lowering

The syntax tree node is lambda.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB2011](../errors/JB2011.md) | effect in a pure position (lambda, derived `let`, top-level `let`, property requirement, `expect` argument, a function that gives `Node` or `Node of A`) | Move the effect into a named function statement. |
| [JB2012](../errors/JB2012.md) | a name bound again in the same function (shadowing or same-block rebinding), with a rename fix. prototype: built | Rename the later binding. A name is bound once. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The formatter prints this text.

```junebug fmt
to main
  items.map(n => n)
```

```output
to main
  items.map(n => n)
```
