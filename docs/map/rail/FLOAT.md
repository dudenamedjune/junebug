# FLOAT

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule FLOAT.

```mermaid
flowchart LR
  n1(( ))
  n2[/digit/]
  n3(( ))
  n4[/digit/]
  n5["."]
  n6[/digit/]
  n7(( ))
  n8[/digit/]
  n9(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 -->|again| n3
  n4 --> n5
  n5 --> n6
  n6 --> n7
  n7 --> n8
  n8 -->|again| n7
  n8 --> n9

```

![FLOAT](FLOAT.svg)

```ebnf
FLOAT          = digit { digit } "." digit { digit } ;
```

