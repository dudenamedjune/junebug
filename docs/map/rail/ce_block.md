# ce_block

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule ce_block.

```mermaid
flowchart LR
  n1(( ))
  n2[/INDENT/]
  n3(( ))
  n4[/ce_inner/]
  n5[/DEDENT/]
  n6(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 -->|again| n3
  n4 --> n5
  n5 --> n6

```

![ce_block](ce_block.svg)

```ebnf
ce_block       = INDENT { ce_inner } DEDENT ;
```

