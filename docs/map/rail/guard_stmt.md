# guard_stmt

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule guard_stmt.

```mermaid
flowchart LR
  n1(( ))
  n2["guard"]
  n3[/expr/]
  n4["else"]
  n5[/expr/]
  n6[/end_line/]
  n7(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 --> n6
  n6 --> n7

```

![guard_stmt](guard_stmt.svg)

```ebnf
guard_stmt     = "guard" expr "else" expr end_line ;
```

