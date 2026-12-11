# upper

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule upper.

```mermaid
flowchart LR
  n1(( ))
  n2[/ASCII A to Z/]
  n3(( ))
  n1 --> n2
  n2 --> n3

```

![upper](upper.svg)

```ebnf
upper          = ? ASCII A to Z ? ;
```

