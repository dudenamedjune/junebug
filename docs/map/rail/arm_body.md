# arm_body

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule arm_body.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/expr/]
  n4[/end_line/]
  n5[/end_line/]
  n6[/block/]
  n7(( ))
  n1 --> n3
  n3 --> n4
  n4 --> n2
  n1 --> n5
  n5 --> n6
  n6 --> n2
  n2 --> n7

```

![arm_body](arm_body.svg)

```ebnf
arm_body       = expr end_line | end_line block ;
```

