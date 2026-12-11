# lower

spec: 0.2.0

sources: grammar/lexical.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule lower.

```mermaid
flowchart LR
  n1(( ))
  n2[/ASCII a to z/]
  n3(( ))
  n1 --> n2
  n2 --> n3

```

![lower](lower.svg)

```ebnf
lower          = ? ASCII a to z ? ;
```

