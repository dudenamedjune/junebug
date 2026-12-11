# field_decl

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule field_decl.

```mermaid
flowchart LR
  n1(( ))
  n2[/LNAME/]
  n3[":"]
  n4[/type/]
  n5[/end_line/]
  n6(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n4
  n4 --> n5
  n5 --> n6

```

![field_decl](field_decl.svg)

```ebnf
field_decl     = LNAME ":" type end_line ;
```

