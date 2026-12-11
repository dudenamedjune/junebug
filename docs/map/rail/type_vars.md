# type_vars

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule type_vars.

```mermaid
flowchart LR
  n1(( ))
  n2["of"]
  n3[/UNAME/]
  n4(( ))
  n5["and"]
  n6[/UNAME/]
  n7(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 --> n6
  n6 -->|again| n4
  n6 --> n7

```

![type_vars](type_vars.svg)

```ebnf
type_vars      = "of" UNAME { "and" UNAME } ;
```

