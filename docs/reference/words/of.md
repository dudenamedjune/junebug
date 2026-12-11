# of

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `of`.

This word is one keyword.

The concept map files this word under types.

## Grammar

The grammar rule is type_vars.

```ebnf
type_vars      = "of" UNAME { "and" UNAME } ;
```

## Meaning

The type rule is in SPEC §8.5.

> **a block's value** is its last statement. if the enclosing function `gives` a type, the last statement **must** be an expression, an `if` with an `else`, or a `match`, or JB2014. **`guard c else e`** evaluates `e` as the function's result when `c` is false. inside a `test`, `e` **must** be `fail …`.

## Lowering

The word of marks type arguments on a tname node.

- [tname](../nodes/tname.md)

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB2013](../errors/JB2013.md) | `T or T` | Write two different types on the two sides of or. |
| [JB2017](../errors/JB2017.md) | a `Map` or `Set` key that contains a `Float` | Do not use Float as a Map or Set key. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The formatter prints this text.

```junebug fmt
to id(xs: List of Int) gives Int
  1
```

```output
to id(xs: List of Int) gives Int
  1
```
