# unary_expr

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule unary_expr.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3["-"]
  n4[/unary_expr/]
  n5["try"]
  n6[/unary_expr/]
  n7[/postfix_expr/]
  n8(( ))
  n1 --> n3
  n3 --> n4
  n4 --> n2
  n1 --> n5
  n5 --> n6
  n6 --> n2
  n1 --> n7
  n7 --> n2
  n2 --> n8

```

![unary_expr](unary_expr.svg)

```ebnf
unary_expr     = "-" unary_expr | "try" unary_expr | postfix_expr ;
```

