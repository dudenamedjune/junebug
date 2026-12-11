# block

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule block.

```mermaid
flowchart LR
  n1(( ))
  n2[/INDENT/]
  n3[/stmt_line/]
  n4(( ))
  n5[/stmt_line/]
  n6[/DEDENT/]
  n7(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 -->|again| n4
  n5 --> n6
  n6 --> n7

```

![block](block.svg)

```ebnf
block          = INDENT stmt_line { stmt_line } DEDENT ;
```

