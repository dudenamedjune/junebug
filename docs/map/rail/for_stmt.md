# for_stmt

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule for_stmt.

```mermaid
flowchart LR
  n1(( ))
  n2["for each"]
  n3[/LNAME/]
  n4["in"]
  n5[/expr/]
  n6[/end_line/]
  n7[/block/]
  n8(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 --> n6
  n6 --> n7
  n7 --> n8

```

![for_stmt](for_stmt.svg)

```ebnf
for_stmt       = "for each" LNAME "in" expr end_line block ;
```

