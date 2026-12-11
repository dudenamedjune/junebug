# cmp_expr

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule cmp_expr.

```mermaid
flowchart LR
  n1(( ))
  n2[/add_expr/]
  n3(( ))
  n4[/cmp_op/]
  n5[/add_expr/]
  n6(( ))
  n1 --> n2
  n2 --> n4
  n4 --> n5
  n5 --> n3
  n2 --> n3
  n3 --> n6

```

![cmp_expr](cmp_expr.svg)

```ebnf
cmp_expr       = add_expr [ cmp_op add_expr ] ;
```

