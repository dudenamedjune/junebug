# ce_headed

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule ce_headed.

```mermaid
flowchart LR
  n1(( ))
  n2[/UNAME/]
  n3(( ))
  n4[/ce_atom/]
  n5[":"]
  n6[/end_line/]
  n7[/ce_block/]
  n8(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 -->|again| n3
  n4 --> n5
  n5 --> n6
  n6 --> n7
  n7 --> n8

```

![ce_headed](ce_headed.svg)

```ebnf
ce_headed      = UNAME { ce_atom } ":" end_line ce_block ;
```

