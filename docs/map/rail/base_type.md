# base_type

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule base_type.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/type_name/]
  n4(( ))
  n5["of"]
  n6[/type_arg/]
  n7(( ))
  n8["and"]
  n9[/type_arg/]
  n10["LPAREN"]
  n11[/type/]
  n12["RPAREN"]
  n13(( ))
  n1 --> n3
  n3 --> n5
  n5 --> n6
  n6 --> n7
  n7 --> n8
  n8 --> n9
  n9 -->|again| n7
  n9 --> n4
  n3 --> n4
  n4 --> n2
  n1 --> n10
  n10 --> n11
  n11 --> n12
  n12 --> n2
  n2 --> n13

```

![base_type](base_type.svg)

```ebnf
base_type      = type_name [ "of" type_arg { "and" type_arg } ] | "(" type ")" ;
```

