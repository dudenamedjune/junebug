# add_op

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule add_op.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3["+"]
  n4["-"]
  n5(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n2 --> n5

```

![add_op](add_op.svg)

```ebnf
add_op         = "+" | "-" ;
```

