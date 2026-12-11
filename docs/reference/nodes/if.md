# if

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `if`.

This is a syntax tree node kind.

This node is in the statements group.

The fields from SPEC §6 are quoted below.

> `branches: [{cond, note?, body}]`, `else?: [line]`, `else_note?`

## Grammar

The grammar rule is if_stmt.

```ebnf
if_stmt        = "if" expr end_line block { else_if } [ else_part ] ;
```

## Meaning

The type rule is in SPEC §9.4.

## Lowering

The syntax tree node is if.

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB2014](../errors/JB2014.md) | block or `if` without a value | End the function with a value of the gives type. |
| [JB3001](../errors/JB3001.md) | must-rule | Flatten the nested if. The profile forbids it. |
| [JB2003](../errors/JB2003.md) | type mismatch, including `is` of two types, a non-`Comparable` ordered compare, and a function used as a `Map` or `Set` key | Use one type. is does not convert. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The doc runner executes this subset and prints the text below.

```junebug run
to main
  let n be 1
  if n > 0
    print("yes")
  else
    print("no")
```

```output
yes
```
