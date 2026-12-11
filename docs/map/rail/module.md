# module

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule module.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/top_line/]
  n4(( ))
  n1 --> n2
  n2 --> n3
  n3 -->|again| n2
  n3 --> n4

```

![module](module.svg)

```ebnf
module         = { top_line } ;
```

