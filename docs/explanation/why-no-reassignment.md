# Why no reassignment

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../SPEC.md)

Decision d3 is in SPEC §17.1.

A binding does not change.

You bind a new name.

You fold a list with reduce.

> state is read-only: the only change is an action

> redux, three principles

The doc runner executes this subset and prints the text below.

```junebug run
to main
  let count be 0
  let next be count + 1
  print("{count}")
  print("{next}")
```

```output
0
1
```
