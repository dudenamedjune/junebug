# ce_dot

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule ce_dot.

```mermaid
flowchart LR
  n1(( ))
  n2[/UNAME/]
  n3(( ))
  n4[/ce_atom/]
  n5["."]
  n6(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 -->|again| n3
  n4 --> n5
  n5 --> n6

```

![ce_dot](ce_dot.svg)

```ebnf
ce_dot         = UNAME { ce_atom } "." ;
```

