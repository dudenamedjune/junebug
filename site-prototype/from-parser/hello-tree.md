# Nodes from one parse

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../SPEC.md)

This list is the node kinds in one hello program.

It omits words that the program does not use.

It omits JB codes.

- 
- _str
- call
- do
- fn
- module
- name
- text

The doc runner executes this subset and prints the text below.

```junebug run
to main
  print("hello, world")
```

```output
hello, world
```
