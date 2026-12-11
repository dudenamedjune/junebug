# postfix_expr

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule postfix_expr.

```mermaid
flowchart LR
  n1(( ))
  n2[/primary/]
  n3(( ))
  n4[/postfix/]
  n5(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 -->|again| n3
  n4 --> n5

```

![postfix_expr](postfix_expr.svg)

```ebnf
postfix_expr   = primary { postfix } ;
```

