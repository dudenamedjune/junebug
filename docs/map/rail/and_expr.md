# and_expr

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule and_expr.

```mermaid
flowchart LR
  n1(( ))
  n2[/not_expr/]
  n3(( ))
  n4["and"]
  n5[/not_expr/]
  n6(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 -->|again| n3
  n5 --> n6

```

![and_expr](and_expr.svg)

```ebnf
and_expr       = not_expr { "and" not_expr } ;
```

