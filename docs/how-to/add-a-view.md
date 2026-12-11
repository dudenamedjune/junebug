# Add a view

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../SPEC.md)

A screen is an ordinary function.

The word screen is not in the grammar.

SPEC §14.6 says the result is a tree of plain data.

An adapter receives the nodes from SPEC §14.6.

It paints them.

This page does not call an adapter.

The formatter prints the function.

The formatter prints this text.

```junebug fmt
type Action is one of
  increment

type Role is one of
  title

to screen(count: Int)
  text(value: "count {count}", role: Role.title)
```

```output
type Action is one of
  increment

type Role is one of
  title

to screen(count: Int)
  text(value: "count {count}", role: Role.title)
```
