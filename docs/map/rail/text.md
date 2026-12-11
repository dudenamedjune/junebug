# text

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule text.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/TEXT/]
  n4[/TEXT_HEAD/]
  n5[/expr/]
  n6(( ))
  n7[/TEXT_MID/]
  n8[/expr/]
  n9[/TEXT_TAIL/]
  n10(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n5
  n5 --> n6
  n6 --> n7
  n7 --> n8
  n8 -->|again| n6
  n8 --> n9
  n9 --> n2
  n2 --> n10

```

![text](text.svg)

```ebnf
text           = TEXT | TEXT_HEAD expr { TEXT_MID expr } TEXT_TAIL ;
```

