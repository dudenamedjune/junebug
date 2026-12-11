# for each

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `for each`.

This phrase is one token.

The concept map files this word under values.

## Grammar

The grammar rule is for_stmt.

```ebnf
for_stmt       = "for each" LNAME "in" expr end_line block ;
```

## Meaning

The type rule is in SPEC §9.4.

## Lowering

The syntax tree node is for.

- [for](../nodes/for.md)

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB1005](../errors/JB1005.md) | another language's keyword (the hint says what to write) | Write the junebug word named in the message. |
| [JB2012](../errors/JB2012.md) | a name bound again in the same function (shadowing or same-block rebinding), with a rename fix. prototype: built | Rename the later binding. A name is bound once. |

## Foreign spellings

| written | code | answer |
| --- | --- | --- |
| while | [JB1005](../errors/JB1005.md) | the junebug construct, named in the hint |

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
