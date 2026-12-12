# ce_rest

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule ce_rest.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/ce_dot/]
  n4[/end_line/]
  n5[/ce_headed/]
  n6(( ))
  n1 --> n3
  n3 --> n4
  n4 --> n2
  n1 --> n5
  n5 --> n2
  n2 --> n6

```

![ce_rest](ce_rest.svg)

```ebnf
ce_rest        = ce_dot end_line | ce_headed ;
```

