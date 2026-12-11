# else_part

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule else_part.

```mermaid
flowchart LR
  n1(( ))
  n2["else"]
  n3[/end_line/]
  n4[/block/]
  n5(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5

```

![else_part](else_part.svg)

```ebnf
else_part      = "else" end_line block ;
```

