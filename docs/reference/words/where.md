# where

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `where`.

This word is one keyword.

The concept map files this word under types.

## Grammar

The grammar rule is where_clause.

```ebnf
where_clause   = "where" constraint { "," constraint } ;
```

## Meaning

The type rule is in SPEC §8.5.

> **a block's value** is its last statement. if the enclosing function `gives` a type, the last statement **must** be an expression, an `if` with an `else`, or a `match`, or JB2014. **`guard c else e`** evaluates `e` as the function's result when `c` is false. inside a `test`, `e` **must** be `fail …`.

## Lowering

The syntax tree node is fn.

- [fn](../nodes/fn.md)

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

No routed code is attached to this spelling.

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The formatter prints this text.

```junebug fmt
to biggest(xs: List of T) gives T where T: Equatable
  xs
```

```output
to biggest(xs: List of T) gives T where T: Equatable
  xs
```
