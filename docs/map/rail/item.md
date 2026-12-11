# item

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule item.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3(( ))
  n4["export"]
  n5[/decl/]
  n6[/use_decl/]
  n7[/test_decl/]
  n8(( ))
  n1 --> n4
  n4 --> n3
  n1 --> n3
  n3 --> n5
  n5 --> n2
  n1 --> n6
  n6 --> n2
  n1 --> n7
  n7 --> n2
  n2 --> n8

```

![item](item.svg)

```ebnf
item           = [ "export" ] decl | use_decl | test_decl ;
```

