# Pipeline prototype

spec: 0.2.0

sources: grammar/syntax.ebnf, grammar/lexical.ebnf, SPEC.md, tools/checker/src/parse.rs, tools/checker/src/total/eval.rs

- [SPEC.md](../../SPEC.md)

This diagram is the pipeline.

IR and targets are spec only.

```mermaid
flowchart LR
  source[source text] --> lexer --> parser --> tree[syntax tree] --> checker --> ir[IR] --> targets
```

