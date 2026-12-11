# arm

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule arm.

```mermaid
flowchart LR
  n1(( ))
  n2[/pattern/]
  n3(( ))
  n4["if"]
  n5[/expr/]
  n6["=>"]
  n7[/arm_body/]
  n8(( ))
  n1 --> n2
  n2 --> n4
  n4 --> n5
  n5 --> n3
  n2 --> n3
  n3 --> n6
  n6 --> n7
  n7 --> n8

```

![arm](arm.svg)

```ebnf
arm            = pattern [ "if" expr ] "=>" arm_body ;
```

