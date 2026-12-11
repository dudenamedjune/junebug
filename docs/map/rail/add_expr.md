# add_expr

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule add_expr.

```mermaid
flowchart LR
  n1(( ))
  n2[/mul_expr/]
  n3(( ))
  n4[/add_op/]
  n5[/mul_expr/]
  n6(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 -->|again| n3
  n5 --> n6

```

![add_expr](add_expr.svg)

```ebnf
add_expr       = mul_expr { add_op mul_expr } ;
```

