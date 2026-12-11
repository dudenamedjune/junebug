# let

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../SPEC.md)

This small page shows one binding.

The full word page lives in the reference set.

The doc runner executes this subset and prints the text below.

```junebug run
to main
  let total be 2 + 3
  print("{total}")
```

```output
5
```
