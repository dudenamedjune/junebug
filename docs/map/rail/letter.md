# letter

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule letter.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/lower/]
  n4[/upper/]
  n5(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n2 --> n5

```

![letter](letter.svg)

```ebnf
letter         = lower | upper ;
```

