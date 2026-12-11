# mul_op

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule mul_op.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3["*"]
  n4["/"]
  n5["mod"]
  n6(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n1 --> n5
  n5 --> n2
  n2 --> n6

```

![mul_op](mul_op.svg)

```ebnf
mul_op         = "*" | "/" | "mod" ;
```

