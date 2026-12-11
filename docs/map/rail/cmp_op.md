# cmp_op

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule cmp_op.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3["is"]
  n4["is not"]
  n5["<"]
  n6["<="]
  n7[">"]
  n8[">="]
  n9(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n1 --> n5
  n5 --> n2
  n1 --> n6
  n6 --> n2
  n1 --> n7
  n7 --> n2
  n1 --> n8
  n8 --> n2
  n2 --> n9

```

![cmp_op](cmp_op.svg)

```ebnf
cmp_op         = "is" | "is not" | "<" | "<=" | ">" | ">=" ;
```

