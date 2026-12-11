# or_rhs

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule or_rhs.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3["nothing"]
  n4[/base_type/]
  n5(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n2 --> n5

```

![or_rhs](or_rhs.svg)

```ebnf
or_rhs         = "nothing" | base_type ;
```

