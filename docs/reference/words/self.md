# self

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../../SPEC.md)

## Spelling

The spelling is `self`.

This word is one keyword.

The concept map files this word under values.

## Grammar

The grammar rule is primary.

```ebnf
primary        = INT | FLOAT | text | "true" | "false" | "nothing" | "self"
               | LNAME | UNAME | list_lit | "(" expr ")" ;
```

## Meaning

The type rule is in SPEC §8.2.3.

> §8.2.4 `v with (f: e, …)` is a copy of struct v with the named fields replaced. naming a derived `let` or an unknown field is JB2009.

## Lowering

The syntax tree node is self.

- [self](../nodes/self.md)

SPEC §2.6 names native code through LLVM, and Wasm.

It does not give a per-node LLVM form.

It does not give a per-node Wasm form.

This page does not invent one.

## Errors

| code | summary | fix |
| --- | --- | --- |
| [JB2009](../errors/JB2009.md) | bad `with` field or derived field passed | Name a stored field. A derived let is not stored. |

## Foreign spellings

No row in SPEC §7.4 names this spelling.

## Example

The formatter prints this text.

```junebug fmt
type Box has
  n: Int
  to read gives Int
    self.n
```

```output
type Box has
  n: Int
  to read gives Int
    self.n
```
