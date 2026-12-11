# case_decl

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule case_decl.

```mermaid
flowchart LR
  n1(( ))
  n2[/LNAME/]
  n3(( ))
  n4["LPAREN"]
  n5[/params/]
  n6["RPAREN"]
  n7[/end_line/]
  n8(( ))
  n1 --> n2
  n2 --> n4
  n4 --> n5
  n5 --> n6
  n6 --> n3
  n2 --> n3
  n3 --> n7
  n7 --> n8

```

![case_decl](case_decl.svg)

```ebnf
case_decl      = LNAME [ "(" params ")" ] end_line ;
```

