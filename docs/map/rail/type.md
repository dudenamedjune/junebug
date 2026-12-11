# type

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule type.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/fn_type/]
  n4[/base_type/]
  n5(( ))
  n6["or"]
  n7[/or_rhs/]
  n8(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n6
  n6 --> n7
  n7 --> n5
  n4 --> n5
  n5 --> n2
  n2 --> n8

```

![type](type.svg)

```ebnf
type           = fn_type | base_type [ "or" or_rhs ] ;
```

