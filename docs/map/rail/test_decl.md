# test_decl

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule test_decl.

```mermaid
flowchart LR
  n1(( ))
  n2["test"]
  n3[/TEXT/]
  n4[/end_line/]
  n5[/block/]
  n6(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 --> n6

```

![test_decl](test_decl.svg)

```ebnf
test_decl      = "test" TEXT end_line block ;
```

