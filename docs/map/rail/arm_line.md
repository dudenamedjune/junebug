# arm_line

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule arm_line.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/trivia/]
  n4[/arm/]
  n5(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n2 --> n5

```

![arm_line](arm_line.svg)

```ebnf
arm_line       = trivia | arm ;
```

