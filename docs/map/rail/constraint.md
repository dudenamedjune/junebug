# constraint

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule constraint.

```mermaid
flowchart LR
  n1(( ))
  n2[/UNAME/]
  n3[":"]
  n4[/UNAME/]
  n5(( ))
  n6["and"]
  n7[/UNAME/]
  n8(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 --> n6
  n6 --> n7
  n7 -->|again| n5
  n7 --> n8

```

![constraint](constraint.svg)

```ebnf
constraint     = UNAME ":" UNAME { "and" UNAME } ;
```

