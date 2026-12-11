# where_clause

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule where_clause.

```mermaid
flowchart LR
  n1(( ))
  n2["where"]
  n3[/constraint/]
  n4(( ))
  n5[","]
  n6[/constraint/]
  n7(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 --> n6
  n6 -->|again| n4
  n6 --> n7

```

![where_clause](where_clause.svg)

```ebnf
where_clause   = "where" constraint { "," constraint } ;
```

