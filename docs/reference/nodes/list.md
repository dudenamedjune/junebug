# list

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `list`.

This is a syntax tree node kind.

This node is in the expressions group.

The fields from SPEC §6 are quoted below.

> {items}

## Grammar

The grammar rule is list_lit.

```ebnf
list_lit       = "[" [ expr { "," expr } ] "]" ;
```

## Meaning

The type rule is in SPEC §14.3.

## Lowering

The syntax tree node is list.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

No routed code is attached to this spelling.

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The doc runner executes this subset and prints the text below.

```junebug run
to main
  for each word in ["one", "two"]
    print(word)
```

```output
one
two
```
