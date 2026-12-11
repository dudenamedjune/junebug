# TEXT_HEAD

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule TEXT_HEAD.

```mermaid
flowchart LR
  n1(( ))
  n2["QUOTE"]
  n3(( ))
  n4[/text_char/]
  n5["LBRACE"]
  n6(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 -->|again| n3
  n4 --> n5
  n5 --> n6

```

![TEXT_HEAD](TEXT_HEAD.svg)

```ebnf
TEXT_HEAD      = '"' { text_char } "{" ;
```

