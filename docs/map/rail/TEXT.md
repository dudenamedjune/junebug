# TEXT

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule TEXT.

```mermaid
flowchart LR
  n1(( ))
  n2["QUOTE"]
  n3(( ))
  n4[/text_char/]
  n5["QUOTE"]
  n6(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 -->|again| n3
  n4 --> n5
  n5 --> n6

```

![TEXT](TEXT.svg)

```ebnf
TEXT           = '"' { text_char } '"' ;
```

