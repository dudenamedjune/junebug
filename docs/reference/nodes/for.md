# for

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `for`.

This is a syntax tree node kind.

This node is in the statements group.

The fields from SPEC §6 are quoted below.

> `var`, `iter`, `note?`, `body`

## Grammar

The grammar rule is for_stmt.

```ebnf
for_stmt       = "for each" LNAME "in" expr end_line block ;
```

## Meaning

The type rule is in SPEC §9.4.

## Lowering

The syntax tree node is for.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB2012](../errors/JB2012.md) | a name bound again in the same function (shadowing or same-block rebinding), with a rename fix. prototype: built | Rename the later binding. A name is bound once. |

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
