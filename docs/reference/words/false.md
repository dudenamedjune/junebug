# false

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `false`.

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

The evaluation rule is in SPEC §9.8.

## Lowering

The syntax tree node is bool.

- [bool](../nodes/bool.md)

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB2016](../errors/JB2016.md) | `and`, `or` or `not` given a non-`Bool` | Pass Bool to and, or, and not. |
| [JB2003](../errors/JB2003.md) | type mismatch, including `is` of two types, a non-`Comparable` ordered compare, and a function used as a `Map` or `Set` key | Use one type. is does not convert. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The operator checker evaluates this function and gives the value below.

```junebug eval
to probe()
  false
```

```output
false
```
