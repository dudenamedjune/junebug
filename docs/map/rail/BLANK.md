# BLANK

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule BLANK.

```mermaid
flowchart LR
  n1(( ))
  n2[/one or more blank lines, emitted once (see §4.7)/]
  n3(( ))
  n1 --> n2
  n2 --> n3

```

![BLANK](BLANK.svg)

```ebnf
BLANK          = ? one or more blank lines, emitted once (see §4.7) ? ;
```

