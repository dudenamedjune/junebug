# decl

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule decl.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/fn_decl/]
  n4[/struct_decl/]
  n5[/enum_decl/]
  n6[/protocol_decl/]
  n7[/let_decl/]
  n8(( ))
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
  n2 --> n8

```

![decl](decl.svg)

```ebnf
decl           = fn_decl | struct_decl | enum_decl | protocol_decl | let_decl ;
```

