# mul_expr

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule mul_expr.

```mermaid
flowchart LR
  n1(( ))
  n2[/unary_expr/]
  n3(( ))
  n4[/mul_op/]
  n5[/unary_expr/]
  n6(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 -->|again| n3
  n5 --> n6

```

![mul_expr](mul_expr.svg)

```ebnf
mul_expr       = unary_expr { mul_op unary_expr } ;
```

