# not_expr

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule not_expr.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3["not"]
  n4[/not_expr/]
  n5[/cmp_expr/]
  n6(( ))
  n1 --> n3
  n3 --> n4
  n4 --> n2
  n1 --> n5
  n5 --> n2
  n2 --> n6

```

![not_expr](not_expr.svg)

```ebnf
not_expr       = "not" not_expr | cmp_expr ;
```

