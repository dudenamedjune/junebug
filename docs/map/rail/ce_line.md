# ce_line

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule ce_line.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/ce_dot/]
  n4[/ce_rest/]
  n5(( ))
  n1 --> n2
  n2 --> n3
  n3 -->|again| n2
  n3 --> n4
  n4 --> n5

```

![ce_line](ce_line.svg)

```ebnf
ce_line        = { ce_dot } ce_rest ;
```

