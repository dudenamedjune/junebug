# args

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule args.

```mermaid
flowchart LR
  n1(( ))
  n2[/arg/]
  n3(( ))
  n4[","]
  n5[/arg/]
  n6(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 -->|again| n3
  n5 --> n6

```

![args](args.svg)

```ebnf
args           = arg { "," arg } ;
```

