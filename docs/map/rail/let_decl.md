# let_decl

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule let_decl.

```mermaid
flowchart LR
  n1(( ))
  n2["let"]
  n3[/LNAME/]
  n4(( ))
  n5[":"]
  n6[/type/]
  n7["be"]
  n8[/expr/]
  n9[/end_line/]
  n10(( ))
  n1 --> n2
  n2 --> n3
  n3 --> n5
  n5 --> n6
  n6 --> n4
  n3 --> n4
  n4 --> n7
  n7 --> n8
  n8 --> n9
  n9 --> n10

```

![let_decl](let_decl.svg)

```ebnf
let_decl       = "let" LNAME [ ":" type ] "be" expr end_line ;
```

