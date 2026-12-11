# digit

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule digit.

```mermaid
flowchart LR
  n1(( ))
  n2[/ASCII 0 to 9/]
  n3(( ))
  n1 --> n2
  n2 --> n3

```

![digit](digit.svg)

```ebnf
digit          = ? ASCII 0 to 9 ? ;
```

