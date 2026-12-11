# call

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `call`.

This is a syntax tree node kind.

This node is in the expressions group.

The fields from SPEC §6 are quoted below.

> {fn, args: [{label?, value}]}

## Grammar

The grammar rule is postfix_expr.

```ebnf
postfix_expr   = primary { postfix } ;
```

## Meaning

The type rule is in SPEC §8.7.

The evaluation rule is in SPEC §9.1.

## Lowering

The syntax tree node is call.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB2008](../errors/JB2008.md) | missing construction label | Label every stored field in declaration order. |
| [JB2011](../errors/JB2011.md) | effect in a pure position (lambda, derived `let`, top-level `let`, property requirement, `expect` argument, a function that gives `Node` or `Node of A`) | Move the effect into a named function statement. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The doc runner executes this subset and prints the text below.

```junebug run
to main
  print("hello, world")
```

```output
hello, world
```
