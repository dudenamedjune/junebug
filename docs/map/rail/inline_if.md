# inline_if

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule inline_if.

```mermaid
flowchart LR
  n1(( ))
  n2["if"]
  n3[/expr/]
  n4["then"]
  n5[/expr/]
  n6["else"]
  n7[/expr/]
  n8(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 --> n6
  n6 --> n7
  n7 --> n8

```

![inline_if](inline_if.svg)

```ebnf
inline_if      = "if" expr "then" expr "else" expr ;
```

