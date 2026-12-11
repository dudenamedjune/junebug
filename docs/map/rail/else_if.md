# else_if

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule else_if.

```mermaid
flowchart LR
  n1(( ))
  n2["else"]
  n3["if"]
  n4[/expr/]
  n5[/end_line/]
  n6[/block/]
  n7(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 --> n6
  n6 --> n7

```

![else_if](else_if.svg)

```ebnf
else_if        = "else" "if" expr end_line block ;
```

