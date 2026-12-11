# params

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule params.

```mermaid
flowchart LR
  n1(( ))
  n2[/param/]
  n3(( ))
  n4[","]
  n5[/param/]
  n6(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 -->|again| n3
  n5 --> n6

```

![params](params.svg)

```ebnf
params         = param { "," param } ;
```

