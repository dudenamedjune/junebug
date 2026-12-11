# trivia

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule trivia.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/COMMENT/]
  n4[/NEWLINE/]
  n5[/BLANK/]
  n6(( ))
  n1 --> n3
  n3 --> n4
  n4 --> n2
  n1 --> n5
  n5 --> n2
  n2 --> n6

```

![trivia](trivia.svg)

```ebnf
trivia         = COMMENT NEWLINE | BLANK ;
```

