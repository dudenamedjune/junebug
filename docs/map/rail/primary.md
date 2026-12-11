# primary

spec: 0.2.0

sources: grammar/syntax.ebnf, SPEC.md

- [SPEC.md](../../../SPEC.md)

The diagram is generated from the rule primary.

```mermaid
flowchart LR
  n1(( ))
  n2(( ))
  n3[/INT/]
  n4[/FLOAT/]
  n5[/text/]
  n6["true"]
  n7["false"]
  n8["nothing"]
  n9["self"]
  n10[/LNAME/]
  n11[/UNAME/]
  n12[/list_lit/]
  n13["LPAREN"]
  n14[/expr/]
  n15["RPAREN"]
  n16(( ))
  n1 --> n3
  n3 --> n2
  n1 --> n4
  n4 --> n2
  n1 --> n5
  n5 --> n2
  n1 --> n6
  n6 --> n2
  n1 --> n7
  n7 --> n2
  n1 --> n8
  n8 --> n2
  n1 --> n9
  n9 --> n2
  n1 --> n10
  n10 --> n2
  n1 --> n11
  n11 --> n2
  n1 --> n12
  n12 --> n2
  n1 --> n13
  n13 --> n14
  n14 --> n15
  n15 --> n2
  n2 --> n16

```

![primary](primary.svg)

```ebnf
primary        = INT | FLOAT | text | "true" | "false" | "nothing" | "self"
               | LNAME | UNAME | list_lit | "(" expr ")" ;
```

