# NEWLINE

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule NEWLINE.

```mermaid
flowchart LR
  n1(( ))
  n2[/end of a logical line (see §4.6)/]
  n3(( ))
  n1 --> n2
  n2 --> n3

```

![NEWLINE](NEWLINE.svg)

```ebnf
NEWLINE        = ? end of a logical line (see §4.6) ? ;
```

