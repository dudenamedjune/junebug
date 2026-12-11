# stmt_line

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule stmt_line.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/trivia/]
  n4[/stmt/]
  n5(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n2 --> n5

```

![stmt_line](stmt_line.svg)

```ebnf
stmt_line      = trivia | stmt ;
```

