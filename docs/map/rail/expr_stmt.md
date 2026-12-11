# expr_stmt

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule expr_stmt.

```mermaid
flowchart LR
  n1(( ))
  n2[/expr/]
  n3[/end_line/]
  n4(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4

```

![expr_stmt](expr_stmt.svg)

```ebnf
expr_stmt      = expr end_line ;
```

