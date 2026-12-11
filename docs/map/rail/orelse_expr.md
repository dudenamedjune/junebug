# orelse_expr

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule orelse_expr.

```mermaid
flowchart LR
  n1(( ))
  n2[/or_expr/]
  n3(( ))
  n4["or else"]
  n5[/expr/]
  n6(( ))
  n1 --> n2
  n2 --> n4
  n4 --> n5
  n5 --> n3
  n2 --> n3
  n3 --> n6

```

![orelse_expr](orelse_expr.svg)

```ebnf
orelse_expr    = or_expr [ "or else" expr ] ;
```

