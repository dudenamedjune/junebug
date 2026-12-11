# DEDENT

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule DEDENT.

```mermaid
flowchart LR
  n1(( ))
  n2[/indentation decrease (see §4.6)/]
  n3(( ))
  n1 --> n2
  n2 --> n3

```

![DEDENT](DEDENT.svg)

```ebnf
DEDENT         = ? indentation decrease (see §4.6) ? ;
```

