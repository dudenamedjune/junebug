# ce_inner

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule ce_inner.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/trivia/]
  n4[/ce_line/]
  n5(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n2 --> n5

```

![ce_inner](ce_inner.svg)

```ebnf
ce_inner       = trivia | ce_line ;
```

