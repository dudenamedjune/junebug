# Hello

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../SPEC.md)

This page prints one line.

The doc runner executes this subset and prints the text below.

```junebug run
to main
  print("hello, world")
```

```output
hello, world
```
