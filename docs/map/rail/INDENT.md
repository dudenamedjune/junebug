# INDENT

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule INDENT.

```mermaid
flowchart LR
  n1(( ))
  n2[/indentation increase (see §4.6)/]
  n3(( ))
  n1 --> n2
  n2 --> n3

```

![INDENT](INDENT.svg)

```ebnf
INDENT         = ? indentation increase (see §4.6) ? ;
```

