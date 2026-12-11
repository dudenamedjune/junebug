# LNAME

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule LNAME.

```mermaid
flowchart LR
  n1(( ))
  n2[/lower/]
  n3(( ))
  n4(( ))
  n5[/letter/]
  n6[/digit/]
  n7(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n5
  n5 --> n4
  n3 --> n6
  n6 --> n4
  n4 -->|again| n3
  n4 --> n7

```

![LNAME](LNAME.svg)

```ebnf
LNAME          = lower { letter | digit } ;
```

