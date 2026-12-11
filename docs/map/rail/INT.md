# INT

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule INT.

```mermaid
flowchart LR
  n1(( ))
  n2[/digit/]
  n3(( ))
  n4[/digit/]
  n5(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 -->|again| n3
  n4 --> n5

```

![INT](INT.svg)

```ebnf
INT            = digit { digit } ;
```

