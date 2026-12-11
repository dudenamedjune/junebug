# or_expr

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule or_expr.

```mermaid
flowchart LR
  n1(( ))
  n2[/and_expr/]
  n3(( ))
  n4["or"]
  n5[/and_expr/]
  n6(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 -->|again| n3
  n5 --> n6

```

![or_expr](or_expr.svg)

```ebnf
or_expr        = and_expr { "or" and_expr } ;
```

