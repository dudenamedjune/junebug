# expr

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule expr.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/fail_expr/]
  n4[/inline_if/]
  n5[/orelse_expr/]
  n6(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n1 --> n5
  n5 --> n2
  n2 --> n6

```

![expr](expr.svg)

```ebnf
expr           = fail_expr | inline_if | orelse_expr ;
```

