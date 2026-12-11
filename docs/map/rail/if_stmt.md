# if_stmt

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule if_stmt.

```mermaid
flowchart LR
  n1(( ))
  n2["if"]
  n3[/expr/]
  n4[/end_line/]
  n5[/block/]
  n6(( ))
  n7[/else_if/]
  n8(( ))
  n9[/else_part/]
  n10(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 --> n6
  n6 --> n7
  n7 -->|again| n6
  n7 --> n9
  n9 --> n8
  n7 --> n8
  n8 --> n10

```

![if_stmt](if_stmt.svg)

```ebnf
if_stmt        = "if" expr end_line block { else_if } [ else_part ] ;
```

