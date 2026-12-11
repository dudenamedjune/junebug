# match_stmt

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule match_stmt.

```mermaid
flowchart LR
  n1(( ))
  n2["match"]
  n3[/expr/]
  n4[/end_line/]
  n5[/INDENT/]
  n6[/arm_line/]
  n7(( ))
  n8[/arm_line/]
  n9[/DEDENT/]
  n10(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 --> n6
  n6 --> n7
  n7 --> n8
  n8 -->|again| n7
  n8 --> n9
  n9 --> n10

```

![match_stmt](match_stmt.svg)

```ebnf
match_stmt     = "match" expr end_line INDENT arm_line { arm_line } DEDENT ;
```

